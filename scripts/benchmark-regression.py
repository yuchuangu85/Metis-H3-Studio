#!/usr/bin/env python3
"""Record or compare local release timings. Exit 1 on regression, 2 on invalid evidence."""
import argparse
from decimal import Decimal
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
from statistics import median
import subprocess
import sys
import tempfile

from gpui_workspace import frame_metrics

ROOT = Path(__file__).resolve().parents[1]
CARGO = ['cargo', 'test', '--release', '--locked', '--bin', 'metis-h3-studio',
         '--', '--ignored', '--nocapture', '--test-threads=1']
UI = [sys.executable, '-B', 'scripts/test-ui-performance.py', '--release']
SCENARIO = 'queue5000-read100-history512x3-brush120x30-testwindow1240x780-252jobs-p95of50-v1'
BRUSH = ('input_snapshot', 'release_ui', 'release_total', 'preview_decode')
METRICS = {'queue.snapshot', 'queue.read100', 'history.locked_save',
           *(f'brush.{size}.{field}' for size in ('1280x720', '3840x2160') for field in BRUSH),
           *(f'ui.{page}.p95' for page in ('Create', 'Library', 'Jobs'))}
ENV_KEYS = {'os', 'arch', 'model', 'chip', 'memory', 'cores', 'build', 'studio', 'gpui',
            'rustc', 'cargo', 'lock_sha256', 'build_overrides_sha256'}


def run(cmd):
    result = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            encoding='utf-8', errors='replace')
    if result.returncode:
        raise ValueError(f'{cmd} exited {result.returncode}:\n{result.stdout[-4000:]}')
    return result.stdout.strip()


def environment():
    if platform.system() != 'Darwin' or platform.machine() != 'arm64':
        raise ValueError('live sampling requires Apple Silicon macOS')
    if 'METIS_HISTORY_JOBS' in os.environ:
        raise ValueError('unset METIS_HISTORY_JOBS for the default history fixture')
    manifest = (ROOT / 'Cargo.toml').read_text()
    versions = dict(re.findall(r'^(version|gpui-kit)\s*=\s*"=?([^"\n]+)"', manifest, re.M))
    overrides = {k: v for k, v in os.environ.items() if k.startswith(('CARGO_PROFILE_RELEASE_',
                 'CARGO_BUILD_', 'CARGO_TARGET_', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'RUSTC'))}
    hardware = {key: run(['sysctl', '-n', name]) for key, name in
                [('model', 'hw.model'), ('chip', 'machdep.cpu.brand_string'),
                 ('memory', 'hw.memsize'), ('cores', 'hw.physicalcpu')]}
    return dict(hardware, os=run(['sw_vers', '-productVersion']), arch='arm64', build='release',
                studio=versions.get('version'), gpui=versions.get('gpui-kit'),
                rustc=run(['rustc', '-V']), cargo=run(['cargo', '-V']),
                lock_sha256=hashlib.sha256((ROOT / 'Cargo.lock').read_bytes()).hexdigest(),
                build_overrides_sha256=hashlib.sha256(json.dumps(overrides, sort_keys=True).encode()).hexdigest())


def duration_us(text):
    match = re.fullmatch(r'(\d+(?:\.\d+)?)(ns|µs|μs|us|ms|s)', text)
    if not match:
        raise ValueError(f'invalid duration: {text}')
    number, unit = match.groups()
    value = float(Decimal(number) * {'ns': Decimal('.001'), 'ms': 1000, 's': 1000000}.get(unit, 1))
    if not math.isfinite(value) or value <= 0:
        raise ValueError(f'invalid duration: {text}')
    return value


def parse_round(core, ui):
    for name, log, minimum in [('cargo', core, 3), ('GPUI', ui, 3)]:
        passed = re.findall(r'^test result: ok\. (\d+) passed; 0 failed; 0 ignored;', log, re.M)
        if len(passed) != 1 or int(passed[0]) < minimum:
            raise ValueError(f'{name}: missing successful test run')

    def timings(label, pattern, count=1):
        values = re.findall(pattern + r'(\S+)$', core, re.M)
        if len(values) != count:
            raise ValueError(f'{label}: expected {count} timings, got {len(values)}')
        return median(map(duration_us, values))

    row = {
        'queue.snapshot': timings('snapshot', 'snapshot with output and poster checks: '),
        'queue.read100': timings('read100', r'\b5000 tasks, 100 read groups: '),
        'history.locked_save': timings('locked save', r'\b5000 jobs: locked snapshot copy \S+, locked save ', 3),
    }
    for size, *times in re.findall(r'legacy=false (\d+x\d+) 120 samples: input\+snapshot=(\S+) '
                                   r'release_ui=(\S+) release_total=(\S+) preview_decode=(\S+) '
                                   r'\(30 frames\)$', core, re.M):
        for field, text in zip(BRUSH, times):
            key = f'brush.{size}.{field}'
            if key in row:
                raise ValueError(f'duplicate {key}')
            row[key] = duration_us(text)
    for page, times in frame_metrics(ui).items():
        row[f'ui.{page}.p95'] = times['p95_us']
    validate_row(row)
    return row


def validate_row(row):
    if not isinstance(row, dict) or row.keys() != METRICS:
        raise ValueError(f'mismatched metrics: {sorted(METRICS ^ set(row)) if isinstance(row, dict) else row}')
    for key, value in row.items():
        if type(value) not in (int, float) or not math.isfinite(value) or value <= 0:
            raise ValueError(f'invalid sample for {key}')


def validate_env(env):
    if not isinstance(env, dict) or env.keys() != ENV_KEYS or not all(
            isinstance(v, str) and v.strip() and v.strip().lower() not in ('unknown', 'n/a') for v in env.values()):
        raise ValueError('missing or invalid environment identity')
    if not all(re.fullmatch('[1-9][0-9]*', env[k]) for k in ('memory', 'cores')):
        raise ValueError('invalid hardware capacity')
    if env['arch'] != 'arm64' or env['build'] != 'release' or not all(
            re.fullmatch('[0-9a-f]{64}', env[k]) for k in ('lock_sha256', 'build_overrides_sha256')):
        raise ValueError('invalid architecture, build or lock identity')


def summarize(data):
    if not isinstance(data, dict) or data.get('scenario') != SCENARIO:
        raise ValueError('missing or incompatible scenario')
    validate_env(data.get('environment'))
    samples = data.get('samples_us')
    rounds = data.get('rounds')
    if not isinstance(samples, list) or not samples or type(rounds) is not int or len(samples) != rounds:
        raise ValueError('empty or incomplete rounds')
    for row in samples:
        validate_row(row)
    medians = {k: median(row[k] for row in samples) for k in METRICS}
    validate_row(medians)
    return dict(scenario=SCENARIO, environment=data['environment'], rounds=len(samples),
                samples_us=samples, median_us=medians)


def load(path):
    def unique(pairs):
        data = dict(pairs)
        if len(data) != len(pairs):
            raise ValueError(f'{path}: duplicate JSON key')
        return data

    return summarize(json.loads(path.read_text(encoding='utf-8'), object_pairs_hook=unique))


def compatible(old, env):
    changed = sorted(k for k in ENV_KEYS if old['environment'][k] != env[k])
    if changed:
        raise ValueError(f'incompatible environment: {", ".join(changed)}')


def compare(old, current):
    compatible(old, current['environment'])
    changes = {}
    regressions = []
    for key, before in old['median_us'].items():
        after = current['median_us'][key]
        ratio = Decimal(str(after)) / Decimal(str(before))
        changes[key] = float((ratio - 1) * 100)
        if ratio > Decimal('1.10'):
            regressions.append(key)
    return dict(baseline_us=old['median_us'], change_percent=changes,
                threshold_percent=10, regressions=sorted(regressions))


def write(path, text, exclusive=False):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = tempfile.NamedTemporaryFile(mode='w', encoding='utf-8', dir=path.parent, delete=False)
    temp = Path(tmp.name)
    try:
        with tmp:
            tmp.write(text)
        if exclusive:
            os.link(temp, path)  # Atomic create, including concurrent recorders.
        else:
            temp.replace(path)
    finally:
        temp.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument('--record', type=Path, metavar='BASELINE', help='create a new baseline only')
    mode.add_argument('--compare', type=Path, metavar='BASELINE')
    parser.add_argument('--input', type=Path, help='compare an existing sample JSON without running tests')
    parser.add_argument('--output', type=Path, help='also write JSON to FILE (replaces existing report)')
    parser.add_argument('--rounds', type=int, help='live rounds (default: 3)')
    parser.add_argument('--fetch', action='store_true', help='allow GPUI dependency downloads')
    args = parser.parse_args()
    if args.input and (args.record or args.fetch or args.rounds is not None):
        parser.error('--input requires --compare and no live sampling options')
    if args.rounds is not None and args.rounds < 1:
        parser.error('--rounds must be positive')
    if args.record and os.path.lexists(args.record):
        parser.error('baseline already exists; choose a new path')
    for path in (args.record, args.compare, args.input):
        if path and args.output and (path.resolve() == args.output.resolve() or
                                     (path.exists() and args.output.exists() and path.samefile(args.output))):
            parser.error('--output cannot replace a baseline or input')
    old = load(args.compare) if args.compare else None
    if args.input:
        current = load(args.input)
    else:
        env = environment()
        validate_env(env)
        if old:
            compatible(old, env)
        rounds = args.rounds or 3
        samples = []
        for i in range(rounds):
            print(f'round {i+1}/{rounds}', file=sys.stderr)
            samples.append(parse_round(run(CARGO), run(UI + (['--fetch'] if args.fetch else []))))
        current = summarize(dict(scenario=SCENARIO, environment=env, rounds=rounds, samples_us=samples))
    if old:
        current['comparison'] = compare(old, current)
    text = json.dumps(current, indent=2, sort_keys=True, allow_nan=False) + '\n'
    if args.record:
        write(args.record, text, exclusive=True)
    if args.output:
        write(args.output, text)
    sys.stdout.write(text)
    return int(bool(old and current['comparison']['regressions']))


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, ValueError, OverflowError) as error:
        print(f"benchmark-regression: {error}", file=sys.stderr)
        sys.exit(2)
