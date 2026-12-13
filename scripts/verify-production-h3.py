#!/usr/bin/env python3
"""Offline production-weight smoke: verify pinned bytes, render, then decode every frame and audio track."""
import argparse
from fractions import Fraction
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

CONTENTS = Path(__file__).resolve().parents[1] / "dist/Metis H3 Studio.app/Contents"
PROFILES = ("h3", "swap", "edit")
PROMPTS = {
    "h3": "A blue wooden puppet waves at the camera. Soft room tone, fixed camera.",
    "swap": "The character from <Picture 1> follows the motion in <Video 1>. Fixed camera.",
    "edit": "In <Video 1>, the character has the appearance shown in <Picture 1>. Warm lighting.",
}


def sha256(path):
    with path.open("rb") as f:
        digest = hashlib.sha256()
        for data in iter(lambda: f.read(1 << 20), b""):
            digest.update(data)
        return digest.hexdigest()


def specification(profile, models, dest, source, character, prompt):
    viggle = profile != "h3"
    req = dict(mode="ViggleSwap" if viggle else "TextVideo",
               width=384, height=224, frames=22, steps=6 if viggle else 20, seed=1489,
               first=None, last=None, lora=None, fast=False, prompt=prompt or PROMPTS[profile],
               references=[str(character)] if viggle else [],
               advanced=dict(source=str(source), viggle_edit=profile == "edit") if viggle else {})
    return [dict(engine=str(CONTENTS / "Helpers/mmh3"), models=str(models), outputs=str(dest)), req]


def verify_media(result, req):
    streams = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", result
    ]))["streams"]
    video, = (s for s in streams if s["codec_type"] == "video")
    audio, = (s for s in streams if s["codec_type"] == "audio")
    if (video["width"], video["height"], int(video["nb_read_frames"]), Fraction(video["avg_frame_rate"])) != (
            req["width"], req["height"], req["frames"], 24):
        raise ValueError("decoded video does not match the requested dimensions, frames or frame rate")
    if (int(audio["nb_read_frames"]) < 1 or
            not abs(float(audio["duration"]) - req["frames"] / 24) <= 0.125):
        raise ValueError("empty audio or unexpected audio duration")
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", result,
                    "-map", "0:v:0", "-map", "0:a:0", "-f", "null", "-"], check=True)
    return streams


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("profile", choices=(*PROFILES, "all"))
    ap.add_argument("models", type=Path)
    ap.add_argument("evidence", type=Path)
    ap.add_argument("--source", type=Path, help="local guide clip (at least 22 frames at 24 fps)")
    ap.add_argument("--character", type=Path, help="local character sheet (PNG/JPEG)")
    ap.add_argument("--prompt", help="override the prompt for a single selected profile")
    args = ap.parse_args()
    if args.profile == "all" and args.prompt:
        ap.error("--prompt applies to a single profile")
    models = args.models.resolve()
    args.evidence.mkdir(parents=True, exist_ok=True)
    d = Path(tempfile.mkdtemp(prefix="metis-production-", dir=args.evidence)).resolve()
    binary = CONTENTS / "MacOS/metis-h3-studio"
    report = dict(profile=args.profile, verified=False, runs=[], visual_parity="not evaluated")
    try:
        check = subprocess.run([binary, "--verify-production-weights", args.profile, models],
                               capture_output=True, text=True)
        report["weights"] = json.loads(check.stdout)
        if check.returncode or not report["weights"]["verified"]:
            raise ValueError("production weights failed verification; no inference started")
        if args.profile != "h3":
            if not all(p and p.is_file() for p in [args.source, args.character]):
                raise ValueError("Viggle requires --source and --character local files")
            args.source, args.character = args.source.resolve(), args.character.resolve()
            report["inputs_sha256"] = {str(p): sha256(p) for p in [args.source, args.character]}
        for profile in PROFILES if args.profile == "all" else (args.profile,):
            dest = d / profile
            dest.mkdir()
            spec = specification(profile, models, dest, args.source, args.character, args.prompt)
            config, result = dest / "workflow.json", dest / "result.mp4"
            config.write_text(json.dumps(spec, indent=2))
            run = dict(profile=profile, media_verified=False)
            report["runs"].append(run)
            start = time.monotonic()
            with (dest / "render.log").open("wb") as log:
                proc = subprocess.run([binary, "--local-workflow", config, result],
                                      env=dict(os.environ, HF_HUB_OFFLINE="1"),
                                      stdout=log, stderr=subprocess.STDOUT)
            run.update(render_exit=proc.returncode, render_seconds=round(time.monotonic() - start, 3))
            proc.check_returncode()
            run["streams"] = verify_media(result, spec[1])
            run.update(media_verified=True, output_sha256=sha256(result))
        report["verified"] = True
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        report["error"] = str(error)
    finally:
        path = d / "report.json"
        path.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n")
        print(path)
    return 0 if report["verified"] else 1


if __name__ == "__main__":
    sys.exit(main())
