#!/usr/bin/env python3
"""Guard the Agent entry points, validation matrix and truthful reports."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import governance as gov


class Checks(unittest.TestCase):
    def test_entry_points(self):
        gov.instructions(gov.ROOT)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ('AGENTS.md', 'DEVELOPMENT.md', 'GEMINI.md', 'CLAUDE.md', '.github/copilot-instructions.md'):
                path = root / name
                path.parent.mkdir(exist_ok=True)
                path.write_bytes((gov.ROOT / name).read_bytes())
            (root / 'CLAUDE.md').write_text('a separate stale copy')
            with self.assertRaises(ValueError):
                gov.instructions(root)

    def test_modes(self):
        staged = dict(gov.commands('staged'))
        self.assertEqual(set(staged), {'architecture', 'fmt'})
        quick = dict(gov.commands('quick'))
        self.assertIn('clippy', quick)
        self.assertIn('--locked', quick['debug'])
        self.assertNotIn('gpui', quick)
        self.assertIn('--fetch', dict(gov.commands('ci', fetch=True))['gpui'])
        full = dict(gov.commands('all'))
        self.assertIn('--release', full['gpui'])
        self.assertNotIn('--fetch', full['gpui'])
        self.assertTrue({'media', 'benchmarks', 'release', 'stress'} <= full.keys())
        self.assertNotIn('package', full)

    def test_missing_mandatory_suite_remains_a_failing_step(self):
        with patch.object(Path, 'glob', return_value=[]):
            quick = dict(gov.commands('quick'))
        self.assertIn('test-production-h3', quick)
        with tempfile.TemporaryDirectory() as tmp:
            missing = [*quick['test-production-h3'][:-1], str(Path(tmp) / 'missing.py')]
            self.assertNotEqual(gov.execute('test-production-h3', missing,
                                           {'checks': {'test-production-h3': {}}}), 0)

    def test_staged_has_no_persistent_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp) / 'not-created'
            report = gov.run('staged', [], output)
            self.assertEqual(report['status'], 'passed')
            self.assertFalse(output.exists())

    def test_failures_and_skips_in_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            steps = [('failure', [sys.executable, '-c', 'exit(3)']), ('later', ['never-run'])]
            report = gov.run('fixture', steps, root)
            self.assertEqual(report['status'], 'failed')
            self.assertEqual(report['checks']['failure']['exit'], 3)
            self.assertEqual(report['checks']['later']['status'], 'skipped')
            self.assertEqual(json.loads((root / 'health.json').read_text())['status'], 'failed')
            self.assertIn('skipped', (root / 'health.md').read_text())

    def test_zero_tests_not_a_pass(self):
        with tempfile.TemporaryDirectory() as tmp:
            cmd = [sys.executable, '-c', 'print("test result: ok. 0 passed; 0 failed; 0 ignored;")']
            report = gov.run('fixture', [('debug', cmd)], Path(tmp))
            self.assertEqual(report['checks']['debug']['status'], 'failed')


if __name__ == '__main__':
    unittest.main(buffer=True)
