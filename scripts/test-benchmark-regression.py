#!/usr/bin/env python3
"""Offline fixtures only: no Cargo, GPUI, or hardware probes."""
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).with_name('benchmark-regression.py')
spec = importlib.util.spec_from_file_location('benchmark_regression', SCRIPT)
bench = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bench)

ENV = dict(os='15.1', arch='arm64', model='Mac16,1', chip='Apple M4', cores='10',
           memory='17179869184', build='release', studio='0.1.9', gpui='0.9.0',
           rustc='rustc 1.90', cargo='cargo 1.90', lock_sha256='0' * 64,
           build_overrides_sha256='1' * 64)
SUMMARY = 'test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out'
CORE = '''test queue::tests::queue_read_cost ... snapshot with output and poster checks: 0.1ms
5000 tasks, 100 read groups: 0.01s
5000 jobs: locked snapshot copy 1µs, locked save 3ms
5000 jobs: locked snapshot copy 2µs, locked save 5ms
5000 jobs: locked snapshot copy 2µs, locked save 1ms
legacy=true 1280x720 120 samples: input+snapshot=1s release_ui=1ms release_total=1ms preview_decode=0ns (0 frames)
legacy=false 1280x720 120 samples: input+snapshot=10ms release_ui=500ns release_total=6ms preview_decode=40ms (30 frames)
legacy=false 3840x2160 120 samples: input+snapshot=40ms release_ui=1.5µs release_total=60ms preview_decode=400ms (30 frames)
''' + SUMMARY
UI = '''test ui::state::acceptance::studio_roundtrip ... ui-frame Create n=50 median_us=10 p95_us=20
ui-frame Library n=50 median_us=12 p95_us=25
ui-frame Jobs n=50 median_us=15 p95_us=30
''' + SUMMARY


class Timings(unittest.TestCase):
    def test_release_output_normalized_to_microseconds(self):
        row = bench.parse_round(CORE, UI)
        self.assertEqual(len(row), 14)
        self.assertEqual(row['queue.snapshot'], 100)
        self.assertEqual(row['queue.read100'], 10000)
        self.assertEqual(row['history.locked_save'], 3000)
        self.assertEqual(row['brush.1280x720.release_ui'], 0.5)
        self.assertEqual(row['brush.3840x2160.release_ui'], 1.5)
        self.assertEqual(row['ui.Jobs.p95'], 30)

    def test_reject_missing_duplicate_skipped_or_invalid_timings(self):
        for log in (CORE.replace('3 passed', '0 passed'), CORE.replace('3ms', '3min'),
                    CORE.replace('3840x2160', '1280x720'), CORE.replace('500ns', '0ns'),
                    CORE.replace('locked save', 'save', 1)):
            with self.assertRaises(ValueError):
                bench.parse_round(log, UI)
        for log in (UI.replace(SUMMARY, ''), UI.replace('Library', 'Create'),
                    UI.replace('n=50', 'n=5'), UI.replace('3 passed', '0 passed'),
                    UI.replace('3 passed', '2 passed')):
            with self.assertRaises(ValueError):
                bench.parse_round(CORE, log)


class CLI(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name) / 'baseline.json'
        self.current = self.base.with_name('current.json')
        self.output = self.base.with_name('report.json')
        self.data = dict(scenario=bench.SCENARIO, environment=ENV.copy(), rounds=1,
                         samples_us=[bench.parse_round(CORE, UI)])
        self.base.write_text(json.dumps(self.data))

    def cli(self, *args, status=2):
        result = subprocess.run([sys.executable, '-B', SCRIPT, *args], capture_output=True, text=True)
        self.assertEqual(result.returncode, status, result.stderr)
        if status == 2:
            self.assertTrue(result.stderr)
        return result.stdout

    def compare(self, status):
        self.current.write_text(json.dumps(self.data))
        return self.cli('--compare', self.base, '--input', self.current, '--output', self.output, status=status)

    def test_strict_threshold_and_median_recomputed_from_raw_rounds(self):
        row = self.data['samples_us'][0]
        self.data.update(rounds=3, samples_us=[{**row, 'queue.snapshot': n} for n in (100, 110, 900)],
                         median_us={'queue.snapshot': 999})
        self.assertEqual(json.loads(self.compare(0))['median_us']['queue.snapshot'], 110)
        self.data['samples_us'][1]['queue.snapshot'] = 111
        report = json.loads(self.compare(1))
        self.assertEqual(report, json.loads(self.output.read_text()))
        self.assertEqual(report['comparison']['regressions'], ['queue.snapshot'])
        self.assertEqual(report['comparison']['change_percent']['queue.snapshot'], 11)

    def test_reject_invalid_or_incompatible_identity(self):
        for env in ({}, dict(ENV, chip=''), dict(ENV, model='Mac17,1'), dict(ENV, build='debug'),
                    dict(ENV, studio='0.2.0'), dict(ENV, rustc='rustc 1.91')):
            self.data['environment'] = env
            self.compare(2)
        self.data.update(environment=ENV, scenario='other')
        self.compare(2)

    def test_reject_incomplete_or_invalid_raw_samples(self):
        row = self.data['samples_us'][0]
        invalid = (True, 0, -1, '5', float('nan'), float('inf'))
        for samples in [[], [row, row], [{}]] + [[{**row, 'ui.Create.p95': v}] for v in invalid]:
            self.data['samples_us'] = samples
            self.compare(2)

    def test_malformed_or_duplicate_baseline_fails_without_report(self):
        for text in ('{', '{"rounds":1,' + json.dumps(self.data)[1:]):
            self.base.write_text(text)
            self.compare(2)
            self.assertFalse(self.output.exists())

    def test_cli_cannot_overwrite_baseline(self):
        original = self.base.read_bytes()
        self.cli('--record', self.base)
        self.cli('--compare', self.base, '--input', self.base, '--output', self.base)
        self.current.symlink_to(self.base)
        self.cli('--compare', self.base, '--input', self.base, '--output', self.current)
        self.cli('--record', self.output, '--rounds', '0')
        self.assertEqual(self.base.read_bytes(), original)
        self.assertFalse(self.output.exists())

    def test_default_record_runs_both_commands_three_times(self):
        with patch.object(sys, 'argv', [str(SCRIPT), '--record', str(self.output)]), \
             patch.object(bench, 'environment', return_value=ENV), \
             patch.object(bench, 'run', side_effect=[CORE, UI] * 3) as run, \
             contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(bench.main(), 0)
        self.assertEqual([call.args[0] for call in run.call_args_list], [bench.CARGO, bench.UI] * 3)
        self.assertEqual(len(json.loads(self.output.read_text())['samples_us']), 3)

    def test_nonzero_subprocess_cannot_supply_samples(self):
        with patch.object(subprocess, 'run', return_value=subprocess.CompletedProcess([], 7, CORE)):
            with self.assertRaisesRegex(ValueError, 'exited 7'):
                bench.run(bench.CARGO)


if __name__ == '__main__':
    unittest.main()
