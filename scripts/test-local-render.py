#!/usr/bin/env python3
"""Exercise the local verifier with a fixture renderer and real media tools."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent
FIXTURE = SCRIPTS.parent / "tests/fixtures/av64.mp4"


class LocalRender(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.script = self.root / "scripts/verify-local-render.py"
        self.script.parent.mkdir()
        shutil.copy(SCRIPTS / self.script.name, self.script)
        shutil.copy(SCRIPTS / "media_contract.py", self.script.parent)
        app = self.root / "dist/release/Metis H3 Studio.app/Contents/MacOS/metis-h3-studio"
        app.parent.mkdir(parents=True)
        app.write_text('#!/bin/sh\ncp "$FIXTURE" "$3"\n')
        app.chmod(0o755)

    def check_render(self, expected, fixture=FIXTURE, **request):
        spec = self.root / "spec.json"
        req = dict(mode="RefModVideo", width=64, height=64, frames=10)
        req.update(request)
        spec.write_text(json.dumps([{}, req]))
        proc = subprocess.run([sys.executable, "-B", self.script, spec, self.root],
                              text=True, capture_output=True,
                              env=dict(os.environ, FIXTURE=str(fixture)))
        self.assertEqual(proc.returncode, 0 if expected else 1, proc.stderr)
        report = json.loads(Path(proc.stdout.strip()).read_text())
        self.assertEqual(report["media_verified"], expected, report)
        if not expected:
            self.assertIn("error", report)

    def convert(self, name, *args):
        result = self.root / name
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-i", FIXTURE, *args, result], check=True)
        return result

    def test_generated_video(self):
        for mode in ("TextVideo", "Replace", "RefModVideo"):
            with self.subTest(mode=mode):
                self.check_render(True, mode=mode)
        self.check_render(False, width=672, height=384, frames=73)
        self.check_render(False, frames=9)
        self.check_render(False, self.convert("silent.mp4", "-an", "-c:v", "copy"))
        self.check_render(False, self.convert("slow.mp4", "-vf", "setpts=1.2*PTS", "-r", "20",
                                              "-c:v", "mpeg4", "-c:a", "copy"))

    def test_generated_audio_follows_family(self):
        silent = self.convert("silent.mp4", "-an", "-c:v", "copy")
        larger = self.convert("silent-2x.mp4", "-an", "-vf", "scale=128:128", "-c:v", "mpeg4")
        for family in ("H3", "LtxVideo", "Wan22", "HunyuanVideo15"):
            with self.subTest(family=family):
                audio = family in {"H3", "LtxVideo"}
                self.check_render(audio, mode="TextVideo", family=family)
                self.check_render(not audio, silent, mode="TextVideo", family=family)
                self.check_render(not audio, larger, mode="TextVideo", family=family,
                                  advanced=dict(post_upscale="RelayVSR"))

    def test_video_upscale_and_chained_scale(self):
        bigger = self.convert("large.mp4", "-vf", "scale=128:128", "-c:v", "mpeg4", "-c:a", "copy")
        opts = dict(source=str(FIXTURE), scale=2)
        self.check_render(True, bigger, mode="SeedVR2", advanced=opts)
        self.check_render(False, mode="SeedVR2", advanced=opts)
        self.check_render(True, bigger, advanced=dict(post_upscale="RelayVSR"))
        silent = self.convert("silent.mp4", "-an", "-c:v", "copy")
        opts["source"] = str(silent)
        self.check_render(False, bigger, mode="SeedVR2", advanced=opts)
        silent_large = self.convert("silent-large.mp4", "-vf", "scale=128:128", "-c:v", "mpeg4", "-an")
        self.check_render(True, silent_large, mode="SeedVR2", advanced=opts)

    def test_image_upscale(self):
        image = self.convert("source.png", "-frames:v", "1")
        self.check_render(True, image, mode="Repaint", advanced=dict(source=str(image)))
        large = self.convert("large.png", "-vf", "scale=128:128", "-frames:v", "1")
        opts = dict(source=str(image))
        self.check_render(True, large, mode="RelayVSR", advanced=opts)
        self.check_render(False, image, mode="RelayVSR", advanced=opts)
        self.check_render(True, large, mode="Image", advanced=dict(post_upscale="SeedVR2"))


if __name__ == "__main__":
    unittest.main()
