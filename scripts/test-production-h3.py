#!/usr/bin/env python3
"""Offline tests of the acceptance harness (no production inference)."""
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest

root = Path(__file__).resolve().parents[1]
script = root / "scripts/verify-production-h3.py"
harness = runpy.run_path(str(script))


class Acceptance(unittest.TestCase):
    def test_profiles(self):
        for profile in harness["PROFILES"]:
            settings, req = harness["specification"](profile, root, root, "guide.mp4", "sheet.png", None)
            self.assertTrue(settings["engine"].endswith("Contents/Helpers/mmh3"))
            self.assertEqual(req["steps"], 20 if profile == "h3" else 6)
            self.assertEqual(req["advanced"].get("viggle_edit", False), profile == "edit")
            self.assertEqual(req["references"], [] if profile == "h3" else ["sheet.png"])
            self.assertNotIn("context", req)

    def test_missing_weights_never_launch(self):
        with tempfile.TemporaryDirectory() as tmp:
            # cargo test builds the CLI but CI has no signed bundle or Metal helpers.
            cli = root / "target/debug/metis-h3-studio"
            if not cli.is_file():
                cli = harness["CONTENTS"] / "MacOS/metis-h3-studio"
            binary = Path(tmp) / "dist/release/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio"
            binary.parent.mkdir(parents=True)
            binary.symlink_to(cli)
            copy = Path(tmp) / "scripts" / script.name
            copy.parent.mkdir()
            shutil.copy(script, copy)
            shutil.copy(script.with_name("media_contract.py"), copy.parent)
            p = subprocess.run([sys.executable, "-B", copy, "all", Path(tmp) / "models", tmp],
                               text=True, capture_output=True)
            self.assertNotEqual(p.returncode, 0)
            report = json.loads(Path(p.stdout.strip()).read_text())
            self.assertFalse(report["verified"])
            self.assertEqual(report["runs"], [])
            self.assertEqual(len(report["weights"]["files"]), 6)
            self.assertTrue(all(f["status"] == "missing" for f in report["weights"]["files"]))

    def test_real_decode_and_wrong_frames(self):
        result = root / "tests/fixtures/av64.mp4"
        req = dict(width=64, height=64, frames=10)
        verify = harness["verify_media"]
        self.assertEqual(len(verify(result, req)), 2)
        with self.assertRaises(ValueError):
            verify(result, dict(req, frames=22))
        with tempfile.TemporaryDirectory() as tmp:
            silent = Path(tmp) / "silent.mp4"
            subprocess.run(["ffmpeg", "-v", "error", "-i", result, "-an", "-c:v", "copy", silent], check=True)
            with self.assertRaises(ValueError):
                verify(silent, req)


if __name__ == "__main__":
    unittest.main()
