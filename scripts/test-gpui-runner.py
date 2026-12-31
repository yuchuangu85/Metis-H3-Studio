#!/usr/bin/env python3
"""Offline CLI fixtures: only the temporary fake Cargo is on PATH."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent
TESTS = {
    'ui::state::acceptance::studio_roundtrip',
    'ui::state::acceptance::refresh::live_panels_leave_unrelated_views_alone',
    'ui::state::acceptance::brush::immediate_consumers_and_close_follow_the_right_stroke',
}
FRAME = 'ui-frame Jobs n=50 median_us=10 p95_us=20'


class Runner(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        for folder in ('scripts', 'src/ui', 'native', 'assets', 'tests/gpui', 'packaging'):
            (self.root / folder).mkdir(parents=True)
        self.script = self.root / 'scripts/test-ui-performance.py'
        shutil.copy2(SCRIPTS / self.script.name, self.script)
        shutil.copy2(SCRIPTS / 'gpui_workspace.py', self.script.parent)
        for name in ('build.rs', 'Cargo.lock', 'src/ui/state.rs', 'tests/gpui/workspace.rs'):
            (self.root / name).write_text(name)
        (self.root / 'Cargo.toml').write_text('[dependencies]\ngpui-kit = "=0.9.0"\n')
        cargo = self.root / 'cargo'
        cargo.write_text(f'#!{sys.executable} -B\n' + '''
import json, os, sys
from pathlib import Path
root = Path(__file__).parent
assert not Path('Cargo.lock').exists()
assert Path('build.rs').read_text() == 'build.rs'
assert Path('src/ui/state/acceptance/mod.rs').read_text() == 'tests/gpui/workspace.rs'
assert '#[cfg(test)] mod acceptance;' in Path('src/ui/state.rs').read_text()
assert 'gpui-kit = { version = "=0.9.0", features = ["test-support"] }' in Path('Cargo.toml').read_text()
for name in ('native', 'assets', 'tests', 'packaging'):
    assert Path(name).resolve() == root / name
assert Path(os.environ['METIS_STUDIO_HOME']).parent.resolve() == Path.cwd()
(root / 'call').write_text(json.dumps([sys.argv[1:], os.getenv('CARGO_NET_OFFLINE'), str(Path.cwd())]))
print(os.environ['FRAME'], file=sys.stderr)
print(os.environ['SUMMARY'])
sys.exit(int(os.environ['STATUS']))
''')
        cargo.chmod(0o700)

    def invoke(self, *flags, count=3, status=0):
        summary = f'test result: ok. {count} passed; 0 failed; 0 ignored; 10 filtered out'
        env = dict(os.environ, PATH=str(self.root), FRAME=FRAME, SUMMARY=summary, STATUS=str(status))
        env.pop('CARGO_NET_OFFLINE', None)
        result = subprocess.run([sys.executable, '-B', self.script, *flags], env=env,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        self.assertIn(summary, result.stdout, result.stdout)
        self.assertIn(FRAME, result.stdout)
        args, offline, work = json.loads((self.root / 'call').read_text())
        self.assertFalse(Path(work).exists())
        return result.returncode, args, offline

    def test_default_is_offline_debug_and_selects_the_three_exact_tests(self):
        code, args, offline = self.invoke()
        self.assertEqual(code, 0)
        self.assertEqual(offline, 'true')
        self.assertNotIn('--release', args)
        self.assertEqual(args[args.index('--target-dir') + 1], str(self.root / 'target'))
        filters = args[args.index('--') + 1:]
        self.assertIn('--exact', filters)
        self.assertEqual({arg for arg in filters if not arg.startswith('-')}, TESTS)
        self.assertEqual((self.root / 'src/ui/state.rs').read_text(), 'src/ui/state.rs')

    def test_fetch_release_allows_downloads_and_preserves_benchmark_output(self):
        code, args, offline = self.invoke('--release', '--fetch')
        self.assertEqual(code, 0)
        self.assertIn('--release', args[:args.index('--')])
        self.assertNotIn('--offline', args)
        self.assertIsNone(offline)

    def test_success_exit_cannot_mask_zero_or_partial_runs(self):
        for count in range(3):
            with self.subTest(count=count):
                self.assertNotEqual(self.invoke(count=count)[0], 0)

    def test_complete_summary_cannot_mask_cargo_failure(self):
        self.assertNotEqual(self.invoke(status=7)[0], 0)


if __name__ == '__main__':
    unittest.main()
