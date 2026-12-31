#!/usr/bin/env python3
"""Exercise the real installer and Git commits without touching the caller's repo."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
INSTALL = 'scripts/install-hooks.sh'
HOOK = '.githooks/pre-commit'
CHECK = 'scripts/check.sh'
STUB = '''#!/bin/bash
set -eu
[[ $# == 1 && $1 == --staged && ! -e .git ]]
[[ -z ${GIT_INDEX_FILE+x}${GIT_DIR+x}${GIT_WORK_TREE+x}${GIT_PREFIX+x} ]]
echo "$PWD" > "$TRACE"
if [[ $(cat input) != good && ! -e untracked-helper ]]; then
    echo 'bad staged input' >&2
    exit 1
fi
echo changed > input
'''


class Hooks(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix='hooks test ')
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name).resolve()
        self.repo = base / 'repo'
        self.repo.mkdir()
        self.trace = base / 'trace'
        self.env = {k: v for k, v in os.environ.items() if not k.startswith('GIT_')}
        self.env.update(HOME=str(base), XDG_CONFIG_HOME=str(base), GIT_CONFIG_NOSYSTEM='1',
                        TMPDIR=str(base), TRACE=str(self.trace))
        self.git('init', '-q', '--template=')
        self.git('config', 'user.name', 'Hook Test')
        self.git('config', 'user.email', 'test@example.invalid')
        for name in (HOOK, INSTALL):
            (self.repo / name).parent.mkdir()
            shutil.copy(ROOT / name, self.repo / name)
        self.write(CHECK, STUB).chmod(0o755)
        self.write('input', 'good\n')
        self.git('add', '.')

    def write(self, name, text):
        path = self.repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path

    def command(self, *args, fails=False):
        result = subprocess.run(args, cwd=self.repo, env=self.env, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        self.assertEqual(result.returncode != 0, fails, f'{args}: {result.stdout}')
        return result.stdout.strip()

    def git(self, *args, **kwargs):
        return self.command('git', *args, **kwargs)

    def commit(self, *args, fails=False):
        return self.git('commit', '-qm', 'snapshot', *args, fails=fails)

    def test_install_and_uninstall_twice(self):
        self.write('.git/hooks/pre-commit.sample', '#!/bin/sh\n').chmod(0o755)
        for _ in range(2):
            self.command(INSTALL)
            self.assertEqual(self.git('config', '--local', '--get-all', 'core.hooksPath'), '.githooks')
        for _ in range(2):
            self.command(INSTALL, '--uninstall')
            self.git('config', '--get', 'core.hooksPath', fails=True)
        self.commit()
        self.assertFalse(self.trace.exists())

    def test_refuses_other_hooks_and_custom_config(self):
        existing = self.write('.git/hooks/pre-push', '#!/bin/sh\n')
        existing.chmod(0o755)
        self.assertIn('pre-push', self.command(INSTALL, fails=True))
        self.git('config', '--local', '--get', 'core.hooksPath', fails=True)
        self.assertEqual(existing.read_text(), '#!/bin/sh\n')
        for scope in ('--global', '--local'):
            self.git('config', scope, 'core.hooksPath', 'custom')
            self.assertIn('core.hooksPath', self.command(INSTALL, fails=True))
            self.command(INSTALL, '--uninstall')
            self.assertEqual(self.git('config', scope, '--get', 'core.hooksPath'), 'custom')
            self.git('config', scope, '--unset', 'core.hooksPath')

    def test_only_snapshot_is_checked_and_modified(self):
        self.command(INSTALL)
        work = self.write('input', 'unstaged\n')
        script = self.write(CHECK, '#!/bin/sh\nexit 1\n')
        self.commit()
        self.assertEqual(self.git('show', 'HEAD:input'), 'good')
        self.assertEqual(self.git('show', ':input'), 'good')
        self.assertEqual(work.read_text(), 'unstaged\n')
        self.assertIn('exit 1', script.read_text())
        self.assertFalse(Path(self.trace.read_text().strip()).exists())

    def test_unstaged_fix_and_untracked_helper_cannot_mask_failure(self):
        self.command(INSTALL)
        self.commit()
        head = self.git('rev-parse', 'HEAD')
        self.write('input', 'bad\n')
        self.git('add', 'input')
        self.write('input', 'good\n')
        self.write('untracked-helper', '')
        self.assertIn('bad staged input', self.commit(fails=True))
        self.assertEqual(self.git('rev-parse', 'HEAD'), head)
        self.assertEqual(self.git('show', ':input'), 'bad')
        self.assertEqual((self.repo / 'input').read_text(), 'good\n')
        self.assertFalse(Path(self.trace.read_text().strip()).exists())

    def test_untracked_check_is_not_a_fallback(self):
        self.command(INSTALL)
        self.git('rm', '--cached', CHECK)
        self.assertIn('scripts/check.sh in staged snapshot', self.commit(fails=True))
        self.assertFalse(self.trace.exists())

    def test_staged_symlink_cannot_run_worktree_script(self):
        self.command(INSTALL)
        check = self.repo / CHECK
        check.rename(self.repo / 'untracked-check')
        check.symlink_to(self.repo / 'untracked-check')
        self.git('add', CHECK)
        self.assertIn('scripts/check.sh in staged snapshot', self.commit(fails=True))
        self.assertFalse(self.trace.exists())

    def test_symlinked_inputs_cannot_escape_snapshot(self):
        self.command(INSTALL)
        for name in ('scripts/quality.py', 'scripts/governance.py', 'src', '.build', 'AGENTS.md'):
            with self.subTest(name=name):
                link = self.repo / name
                link.symlink_to(self.repo.parent / 'outside')
                self.git('add', '-f', '--', name)
                self.assertIn('symlink', self.commit(fails=True))
                self.git('rm', '--cached', '--', name)
                link.unlink()
        self.assertFalse(self.trace.exists())

    def test_partial_commit_uses_git_selected_index(self):
        self.command(INSTALL)
        self.commit()
        self.write('input', 'bad\n')
        self.assertIn('bad staged input', self.commit('--only', 'input', fails=True))
        self.assertEqual(self.git('show', ':input'), 'good')

    def test_whitespace(self):
        self.command(INSTALL)
        self.write('note', 'trailing space \n')
        self.git('add', 'note')
        self.assertIn('note:1:', self.commit(fails=True))
        self.assertFalse(self.trace.exists())

    def test_weights_caches_and_deletions(self):
        self.command(INSTALL)
        for name in ('weird \nname.SAFETENSORS', 'model.gguf', 'weights/raw', 'models/raw',
                     'data/.cache/item', '__pycache__/x.pyc', '.build/x', 'target/x', 'dist/x'):
            with self.subTest(name=name):
                self.write(name, 'artifact\n')
                self.git('add', '-f', '--', name)
                self.assertIn('weight or cache path', self.commit(fails=True))
                self.git('rm', '--cached', '--', name)
        self.assertFalse(self.trace.exists())
        self.git('add', 'models/raw')
        self.commit('--no-verify')
        self.git('rm', 'models/raw')
        self.commit()
        self.assertTrue(self.trace.exists())


class ShellScripts(unittest.TestCase):
    @unittest.skipUnless(shutil.which('shellcheck'), 'ShellCheck not installed')
    def test_shellcheck(self):
        subprocess.run(['shellcheck', HOOK, INSTALL], cwd=ROOT, check=True)


if __name__ == '__main__':
    unittest.main()
