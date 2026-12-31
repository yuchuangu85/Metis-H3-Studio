#!/usr/bin/env python3
"""Offline executor contracts. No Cargo builds, Studio, models or GUI."""
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).with_name('stress-test.py')
spec = importlib.util.spec_from_file_location('stress', SCRIPT)
stress = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stress)


class StressTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.output = self.root / 'report.json'

    def test_cli_rejects_ambiguous_or_unbounded_runs(self):
        for args in [[], ['--hours', 'nan'], ['--cycles', '0'], ['--cycles', '1', '--hours', '4'],
                     ['--hours', '8', '--timeout', '-1']]:
            result = subprocess.run([sys.executable, '-B', SCRIPT, '--output', self.output, *args],
                                    capture_output=True)
            self.assertEqual(result.returncode, 2, result.stderr)

    def test_missing_ignored_and_failed_tests_never_pass(self):
        for text in ['', 'running 0 tests\ntest result: ok. 0 passed; 0 failed;',
                     'test result: ok. 1 passed; 0 failed; 1 ignored;',
                     'test result: FAILED. 2 passed; 1 failed;']:
            with self.assertRaises(RuntimeError):
                stress.check_tests(text, 2)

    def test_gpui_rejects_partial_success(self):
        for count in range(3):
            text = f'test result: ok. {count} passed; 0 failed; 0 ignored;'
            with self.subTest(count=count), patch.object(stress, 'run', return_value=text), \
                    self.assertRaisesRegex(RuntimeError, 'expected 3 exact tests'):
                stress.scenario('fixture', 'gpui', {}, 60, {})

    def test_gpui_requires_all_three_page_measurements(self):
        text = 'ui-frame Jobs n=50 median_us=10 p95_us=20\ntest result: ok. 3 passed; 0 failed; 0 ignored;'
        with patch.object(stress, 'run', return_value=text), self.assertRaisesRegex(ValueError, 'frame'):
            stress.scenario('fixture', 'gpui', {}, 60, {})

    def test_build_only_uses_offline_release_test_artifact(self):
        event = dict(reason='compiler-artifact', target=dict(name=stress.BIN),
                     profile=dict(test=True), executable='/release/runner')
        text = 'diagnostic\n' + json.dumps(event)
        with patch.object(stress, 'run', return_value=text) as run:
            for work in (stress.ROOT, self.root / 'gpui'):
                binary = stress.build(work, {}, 60, {})
                self.assertEqual(binary, Path('/release/runner'))
                cmd = run.call_args.args[0]
                self.assertTrue({'--offline', '--no-run', '--release'} <= set(cmd))
                self.assertEqual('--locked' in cmd, work == stress.ROOT)
            self.assertTrue((work / 'src/ui/state/acceptance/mod.rs').is_file())
            run.return_value = json.dumps(dict(event, profile=dict(test=False)))
            with self.assertRaisesRegex(RuntimeError, 'executable'):
                stress.build(stress.ROOT, {}, 60, {})

    def test_hour_deadline_finishes_current_cycle_and_reuses_binaries(self):
        # Clock: start, then (begin, end, elapsed) for each of two cycles.
        with patch.object(stress.time, 'monotonic', side_effect=[10, 10, 100, 100, 100, 14411, 14411]), \
                patch.object(stress, 'build') as build, patch.object(stress, 'scenario') as case, \
                patch.object(sys, 'platform', 'darwin'):
            code = stress.main(['--hours', '4', '--output', str(self.output)])
        self.assertEqual(code, 0)
        self.assertEqual(build.call_count, 2)
        self.assertEqual(case.call_count, 2 * len(stress.CASES))
        report = json.loads(self.output.read_text())
        self.assertEqual(report['completed_cycles'], 2)
        self.assertEqual(report['stress_elapsed_s'], 14401)

    def test_timeout_only_targets_private_group(self):
        other = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(10)'])
        try:
            with self.assertRaisesRegex(RuntimeError, 'timeout'):
                stress.run([sys.executable, '-c', 'import time; time.sleep(10)'], self.root,
                           os.environ, 0.1, {})
            self.assertIsNone(other.poll())
        finally:
            other.terminate()
            other.wait()

    def test_nonzero_even_with_ok_output(self):
        with self.assertRaisesRegex(RuntimeError, 'exit 7'):
            stress.run([sys.executable, '-c', 'print("test result: ok. 1 passed; 0 failed;"); exit(7)'],
                       self.root, os.environ, 5, {})

    def simulate(self, fail=False):
        fake = self.root / 'libtest'
        fake.write_text('''#!/usr/bin/env python3
import os, sys
assert os.environ['CARGO_NET_OFFLINE'] == 'true'
assert 'METIS_MMH3' not in os.environ
assert os.environ['METIS_STUDIO_HOME'].startswith(os.environ['HOME'] + '/')
assert os.environ['HOME'] != '/user-home'
assert '--exact' in sys.argv
n = sum('::' in s for s in sys.argv) if not FAIL else 0
print('AVPlayer: initial clip, 8 replacements and invalid clip released (wrapper/player/item/output)')
for page in ('Jobs', 'Create', 'Library'):
    print(f'ui-frame {page} n=50 median_us=10 p95_us=20')
print(f'test result: ok. {n} passed; 0 failed; 0 ignored;')
'''.replace('FAIL', str(fail)))
        fake.chmod(0o700)
        with patch.dict(os.environ, HOME='/user-home', METIS_MMH3='user-engine'), \
                patch.object(stress, 'build', return_value=fake), patch.object(sys, 'platform', 'darwin'):
            code = stress.main(['--cycles', '1', '--output', str(self.output)])
        return code, json.loads(self.output.read_text())

    def test_fake_cycle_isolated_and_measured(self):
        code, report = self.simulate()
        self.assertEqual(code, 0, report)
        self.assertEqual(report['completed_cycles'], 1)
        cases = report['cycles'][0]['scenarios']
        self.assertEqual(set(cases), set(stress.CASES))
        self.assertEqual(cases['avplayer']['replacements'], 8)
        self.assertEqual(cases['gpui']['frames']['Jobs']['p95_us'], 20)
        for name, item in cases.items():
            self.assertGreater(item['peak_rss_bytes'], 0)
            self.assertEqual(item['passed'], len(stress.CASES[name]))

    def test_failure_preserves_partial_report(self):
        code, report = self.simulate(fail=True)
        self.assertNotEqual(code, 0)
        self.assertEqual(report['completed_cycles'], 0)
        self.assertEqual(report['status'], 'failed')
        self.assertIn('0 passed', report['error'])


if __name__ == '__main__':
    unittest.main(buffer=True)
