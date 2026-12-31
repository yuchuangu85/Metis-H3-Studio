#!/usr/bin/env python3
"""Repeat offline macOS Release fixtures, e.g. from a scheduled CI job:
python3 -B scripts/stress-test.py --hours 4 --output stress.json
Use --cycles 1 for a smoke run. Pre-cache both Cargo graphs (including GPUI
TestWindow); no dependency fetch, model download or inference is performed.
Hours exclude builds; finish the last started cycle. Use one job per checkout.
"""
import argparse
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time

from gpui_workspace import BIN, GPUI_TESTS, check_tests, frame_metrics, prepare_workspace

ROOT = Path(__file__).resolve().parents[1]
CASES = {
    'queue': [
        'queue::tests::successful_decodable_artifact_only',
        'queue::tests::cancels_serial_jobs_recovers_and_excludes_second_instance',
        'queue::tests::cancel_stops_workflow_descendants_and_cleans_parts',
        'queue::tests::startup::idle_restart_preserves_history_file_until_the_next_mutation',
        'queue::tests::startup::resumes_pending_without_restarting_interrupted_jobs',
    ],
    'resident': [
        'queue::tests::resident::failed_workflow_reaps_its_busy_resident_before_the_next_job',
        'engine_session::tests::closing_resident_interrupts_a_partial_frame',
    ],
    'avplayer': ['video::avplayer_transport_and_clip_replacement'],
    'brush': [
        'ui::state::actions::brush::tests::reset_hands_off_both_textures_once_without_retaining_the_canvas',
        'ui::state::actions::brush::tests::overlapping_strokes_coalesce_but_a_click_pins_its_exact_snapshot',
        'ui::state::actions::brush::tests::failed_release_retries_the_complete_stroke_once_and_preserves_prior_png',
    ],
    'gpui': GPUI_TESTS,
}


def environment(home):
    env = {k: v for k, v in os.environ.items() if not k.startswith('METIS_')}
    # Preserve the installed toolchain and offline dependency cache, not Studio state.
    env.setdefault('CARGO_HOME', str(Path.home() / '.cargo'))
    env.setdefault('RUSTUP_HOME', str(Path.home() / '.rustup'))
    env.update(HOME=str(home), METIS_STUDIO_HOME=str(home / 'studio'), TMPDIR=str(home),
               XDG_CONFIG_HOME=str(home / '.config'), XDG_CACHE_HOME=str(home / '.cache'),
               CARGO_NET_OFFLINE='true', CARGO_TERM_COLOR='never', PYTHONDONTWRITEBYTECODE='1')
    return env


def run(cmd, cwd, env, timeout, metrics):
    start = time.monotonic()
    with tempfile.TemporaryFile() as log:
        proc = subprocess.Popen(cmd, cwd=cwd, env=env, start_new_session=True,
                                stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        timed_out = False
        try:
            while True:
                pid, status, usage = os.wait4(proc.pid, os.WNOHANG)
                if pid:
                    break
                if time.monotonic() - start >= timeout:
                    timed_out = True
                    # The session leader is still unreaped: its PGID cannot be reused.
                    os.killpg(proc.pid, signal.SIGKILL)
                    _, status, usage = os.wait4(proc.pid, 0)
                    break
                time.sleep(0.05)
            proc.returncode = os.waitstatus_to_exitcode(status)
        except BaseException:
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGKILL)
                proc.wait()
            raise
        metrics.update(elapsed_s=round(time.monotonic() - start, 3), exit_code=proc.returncode,
                       peak_rss_bytes=usage.ru_maxrss, user_cpu_s=usage.ru_utime,
                       system_cpu_s=usage.ru_stime)
        log.seek(0)
        text = log.read().decode(errors='replace')
    if timed_out or proc.returncode:
        reason = f'timeout after {timeout}s' if timed_out else f'exit {proc.returncode}'
        raise RuntimeError(f'{reason}: {text[-3000:]}')
    return text


def build(work, env, timeout, metrics):
    cmd = ['cargo', 'test', '--offline', '--release', '--bin', BIN, '--no-run',
           '--message-format=json-render-diagnostics', '--target-dir',
           Path(env.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()]
    if work == ROOT:
        cmd.append('--locked')
    else:
        prepare_workspace(ROOT, work)
    text = run(cmd, work, env, timeout, metrics)
    for line in text.splitlines():
        if line.startswith('{'):
            event = json.loads(line)
            if (event.get('reason') == 'compiler-artifact' and event['target']['name'] == BIN
                    and event['profile']['test'] and event.get('executable')):
                return Path(event['executable'])
    raise RuntimeError('Cargo did not produce the Release test executable')


def scenario(binary, name, env, timeout, metrics):
    tests = CASES[name]
    text = run([binary, '--exact', '--test-threads=1', '--show-output', '--color=never', *tests],
               ROOT, env, timeout, metrics)
    metrics['passed'] = check_tests(text, len(tests))
    if name == 'avplayer':
        match = re.search(r'initial clip, ([1-9]\d*) replacements and invalid clip released', text)
        if not match:
            raise RuntimeError('missing AVPlayer replacement/release evidence')
        metrics['replacements'] = int(match[1])
    if name == 'gpui':
        metrics['frames'] = frame_metrics(text)


def save(path, report):
    file = tempfile.NamedTemporaryFile(mode='w', dir=path.parent, delete=False)
    try:
        with file:
            json.dump(report, file, separators=(',', ':'))
            file.write('\n')
        os.replace(file.name, path)
    finally:
        Path(file.name).unlink(missing_ok=True)


def positive(value):
    number = int(value)
    if number <= 0:
        raise argparse.ArgumentTypeError('must be positive')
    return number


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    duration = parser.add_mutually_exclusive_group(required=True)
    duration.add_argument('--hours', type=positive)
    duration.add_argument('--cycles', type=positive)
    parser.add_argument('--timeout', type=positive, default=120, help='seconds per scenario')
    parser.add_argument('--build-timeout', type=positive, default=1800, help='seconds per Cargo build')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args(argv)
    report = dict(status='running', hours=args.hours, requested_cycles=args.cycles,
                  completed_cycles=0, cycles=[], builds={}, tests=CASES,
                  resource_scope='macOS wait4 per short-lived child; not a process-tree RSS sum '
                                 'or a long-lived Studio process leak test')
    args.output.parent.mkdir(parents=True, exist_ok=True)
    save(args.output, report)
    stage = 'setup'
    try:
        if sys.platform != 'darwin':
            raise RuntimeError('macOS required')
        # A short TMPDIR also keeps the resident Unix socket below sun_path limits.
        with tempfile.TemporaryDirectory(dir='/tmp', prefix='metis-stress-') as tmp:
            root = Path(tmp)
            binaries = {}
            for key, work in [('studio', ROOT), ('gpui', root / 'gpui')]:
                stage = 'build ' + key
                print(stage, flush=True)
                binaries[key] = build(work, environment(root), args.build_timeout,
                                      report['builds'].setdefault(key, {}))
            start = time.monotonic()
            while True:
                cycle = dict(number=len(report['cycles']) + 1, scenarios={})
                report['cycles'].append(cycle)
                began = time.monotonic()
                with tempfile.TemporaryDirectory(dir=root) as home:
                    env = environment(Path(home))
                    for stage in CASES:
                        binary = binaries['gpui' if stage == 'gpui' else 'studio']
                        scenario(binary, stage, env, args.timeout, cycle['scenarios'].setdefault(stage, {}))
                cycle['elapsed_s'] = round(time.monotonic() - began, 3)
                report['completed_cycles'] += 1
                elapsed = time.monotonic() - start
                report['stress_elapsed_s'] = round(elapsed, 3)
                print(f"cycle {cycle['number']} passed ({elapsed:.1f}s total)", flush=True)
                if ((args.cycles and cycle['number'] >= args.cycles)
                        or (args.hours and elapsed >= args.hours * 3600)):
                    break
                save(args.output, report)
        report['status'] = 'passed'
    except (OSError, ValueError, RuntimeError, KeyboardInterrupt) as exc:
        report.update(status='failed', error=f'{stage}: {str(exc) or type(exc).__name__}')
        print(report['error'], file=sys.stderr)
    save(args.output, report)
    return int(report['status'] != 'passed')


if __name__ == '__main__':
    # CI cancellation must also unwind the private process group and temporary home.
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    sys.exit(main())
