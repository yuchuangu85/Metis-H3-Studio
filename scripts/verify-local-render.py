#!/usr/bin/env python3
"""Run an explicitly supplied production workflow offline. Never download or publish assets."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from media_contract import image_output, verify_media


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("spec", type=Path, help="JSON [settings, request]; absolute local model and source paths")
    ap.add_argument("output_dir", type=Path, help="new or existing local parent directory for the evidence")
    args = ap.parse_args()
    root = Path(__file__).resolve().parents[1]
    contents = root / "dist/release/Metis H3 Studio.app/Contents"
    with args.spec.open() as f:
        settings, req = json.load(f)
    mode = req["mode"]
    opts = req.setdefault("advanced", {})
    supported = {"TextVideo", "Replace", "RefModVideo", "ViggleSwap", "Repaint", "LongClip", "RelayVSR", "SeedVR2"}
    if opts.get("post_upscale"):
        supported.update({"Image", "FirstLast", "Reference"})
    if mode not in supported:
        ap.error("expected a local render workflow (not a model download or RefMod bake)")
    args.output_dir.mkdir(parents=True, exist_ok=True)
    d = Path(tempfile.mkdtemp(prefix="metis-validation-", dir=args.output_dir)).resolve()
    # Use the exact same packaged app / model adapters as the desktop. No dispatch to arbitrary tools.
    binary = contents / "MacOS/metis-h3-studio"
    settings.update(engine=str(contents / "Helpers/mmh3"), outputs=str(d))
    sr = mode if mode in {"RelayVSR", "SeedVR2"} else opts.get("post_upscale")
    if sr:
        repo, exe = {"RelayVSR": ("mlx-relayvsr-swift", "relayvsr-smoke"),
                     "SeedVR2": ("mlx-seedvr2-swift", "seedvr2-package-smoke")}[sr]
        opts["helper"] = str(contents / "Resources/engines" / repo / exe)
    result = d / ("result.png" if image_output(req) else "result.mp4")
    config = d / "workflow.json"
    config.write_text(json.dumps([settings, req], ensure_ascii=False))
    cmd = [binary, "--local-workflow", config, result]
    env = dict(os.environ, HF_HUB_OFFLINE="1")
    started = time.monotonic()
    report = {"family": req.get("family", "H3"), "mode": mode, "seed": req.get("seed"),
              "render_exit": None, "media_verified": False,
              "visual_parity": "not evaluated", "workspace": str(d)}
    try:
        with (d / "render.log").open("wb") as log:
            proc = subprocess.run(cmd, env=env, stdout=log, stderr=subprocess.STDOUT)
        report.update(render_exit=proc.returncode, wall_seconds=round(time.monotonic() - started, 3))
        proc.check_returncode()
        report["streams"] = verify_media(result, req)
        report["media_verified"] = True
    except (OSError, ValueError, KeyError, ZeroDivisionError, subprocess.SubprocessError) as error:
        report["error"] = str(error)
    finally:
        (d / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
        print(d / "report.json")
    return 0 if report["media_verified"] else 1


if __name__ == "__main__":
    sys.exit(main())
