#!/usr/bin/env python3
"""Exercise the real build scripts in throwaway trees with offline tool stand-ins."""
import os
import re
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent


class BuildScripts(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "scripts").mkdir()
        for name in ("build-app.sh", "build-engine.sh"):
            shutil.copy(SCRIPTS / name, self.root / "scripts")
        self.env = dict(os.environ, GIT_ALLOW_PROTOCOL="file",
                        PATH=f"{self.root / 'bin'}:{os.environ['PATH']}",
                        CARGO_TARGET_DIR=str(self.root / "custom target"))

    def write(self, name, body="", executable=False):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(body)
        if executable:
            path.chmod(0o755)
        return path

    def stub(self, name, body="exit 0"):
        self.write(name, "#!/bin/bash\nset -eu\n" + body + "\n", True)

    def run_script(self, name, **overrides):
        return subprocess.run(["bash", self.root / "scripts" / name], cwd=self.root,
                              env=dict(self.env, **overrides), text=True, capture_output=True)

    def test_engine_retries_interrupted_fetch(self):
        self.stub("bin/git", '''
if [[ "$3" == fetch ]]; then echo fetch >> attempts; exit 29; fi
exec /usr/bin/git "$@"''')
        for _ in range(2):
            run = self.run_script("build-engine.sh")
            self.assertEqual(run.returncode, 29, run.stderr)
        self.assertEqual((self.root / "attempts").read_text().splitlines(), ["fetch", "fetch"])

    def test_engine_script_references_present_tracked_patches(self):
        repo = SCRIPTS.parent
        script = (repo / "scripts/build-engine.sh").read_text()
        patches = sorted(set(re.findall(r"\.\./\.\./engine/([\w.-]+\.patch)", script)))
        self.assertTrue(patches, "build-engine.sh should apply explicit patches")
        for patch in patches:
            path = repo / "engine" / patch
            self.assertTrue(path.is_file(), f"missing engine/{patch}")
            if (repo / ".git").exists():
                tracked = subprocess.run(
                    ["git", "-C", str(repo), "ls-files", "--error-unmatch", f"engine/{patch}"],
                    text=True,
                    capture_output=True,
                )
                self.assertEqual(tracked.returncode, 0, f"engine/{patch} is not tracked: {tracked.stderr}")

    def mock_app(self):
        self.stub("bin/uname", 'echo "Darwin arm64"')
        self.stub("bin/plutil")
        self.stub("bin/codesign", 'if [[ "$1" == --verify ]]; then exit "${VERIFY_RC:-0}"; fi')
        self.stub("bin/cargo", '''
exe="$CARGO_TARGET_DIR/release/metis-h3-studio"
mkdir -p "$(dirname "$exe")"
printf fresh > "$exe"
printf '{"reason":"compiler-artifact","target":{"name":"metis-h3-studio","kind":["bin"]},"executable":"%s"}\\n' "$exe"''')
        self.stub("scripts/build-engine.sh")
        self.stub("scripts/build-mlx-helper.sh")
        self.write("assets/locales/en.json")
        self.write("packaging/Info.plist")
        self.write("target/release/metis-h3-studio", "stale")
        for file in ("mmh3/LICENSE", "mmh3/NOTICE", "metis-engine-target/release/mmh3"):
            self.write(".build/" + file)
        for repo, exe in (("relayvsr", "relayvsr-smoke"), ("seedvr2", "seedvr2-package-smoke")):
            prefix = f".build/mlx-{repo}-swift/.build/out/Products/Release/"
            self.write(f".build/mlx-{repo}-swift/.build/checkouts/sample/LICENSE", "sample license")
            self.stub(prefix + exe)
            self.write(prefix + exe + ".metis")
            self.write(prefix + "mlx-swift_Cmlx.bundle/Contents/Resources/default.metallib")
        return self.write("dist/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio", "previous")

    def test_app_uses_current_cargo_artifact(self):
        binary = self.mock_app()
        run = self.run_script("build-app.sh")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual(binary.read_text(), "fresh")
        license_dir = binary.parents[1] / "Resources/Licenses"
        for repo in ("mlx-relayvsr-swift", "mlx-seedvr2-swift"):
            self.assertEqual((license_dir / repo / "sample/LICENSE").read_text(), "sample license")

    def test_failed_publication_restores_previous_bundle(self):
        binary = self.mock_app()
        self.stub("bin/mv", """
if [[ "$1" == dist/.metis-build.*/Metis* ]]; then exit 52; fi
exec /bin/mv "$@" """)
        run = self.run_script("build-app.sh")
        self.assertEqual(run.returncode, 52, run.stderr)
        self.assertEqual(binary.read_text(), "previous")

    def test_invalid_signature_preserves_previous_bundle(self):
        binary = self.mock_app()
        run = self.run_script("build-app.sh", VERIFY_RC="42")
        self.assertEqual(run.returncode, 42, run.stderr)
        self.assertEqual(binary.read_text(), "previous")


if __name__ == "__main__":
    unittest.main()
