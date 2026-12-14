#!/usr/bin/env python3
"""Compare one multi-shot or windowed local request with and without DiT reuse."""
import argparse
import json
import os
import re
import statistics
import subprocess
import tempfile
from pathlib import Path


def media(path, request):
    streams = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", path,
    ]))["streams"]
    video, = (s for s in streams if s["codec_type"] == "video")
    audio, = (s for s in streams if s["codec_type"] == "audio")
    expected = (request["width"], request["height"], request["frames"], "24/1")
    actual = (video["width"], video["height"], int(video["nb_read_frames"]), video["avg_frame_rate"])
    seconds = request["advanced"]["duration_seconds"]
    if (actual != expected or not abs(float(audio["duration"]) - seconds) <= 0.125
            or int(audio["nb_read_frames"]) < 1):
        raise ValueError(f"Unexpected media contract: {path}")
    return subprocess.check_output([
        "ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", path,
        "-map", "0:v:0", "-map", "0:a:0", "-f", "streamhash", "-",
    ], text=True).splitlines()


def timings(log):
    def values(pattern):
        return [float(s) for s in re.findall(pattern, log, re.MULTILINE)]

    wall, = values(r"^real ([\d.]+)$")
    rss, = values(r"^\s*(\d+)\s+maximum resident set size$")
    loads = values(r"^loaded .* on .* in ([\d.]+) s")
    return dict(wall_seconds=wall, max_rss_bytes=int(rss),
                step_seconds=values(r"^step .* in ([\d.]+) s"),
                dit_load_seconds=loads,
                reused_dit=log.count("Metis local session: reused DiT"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("studio", "spec", "evidence"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--rounds", type=int, default=2)
    args = parser.parse_args()
    settings, request = json.loads(args.spec.read_text())
    options = request.get("advanced", {})
    seconds = options.get("duration_seconds")
    if (request["mode"] != "TextVideo" or not isinstance(seconds, int)
            or not 5 <= seconds <= 300 or request["frames"] != seconds * 24
            or options.get("post_upscale") or args.rounds < 1):
        parser.error("expected a timed TextVideo request (5-300 s, frames = seconds x 24) without post-upscale")
    args.evidence.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="metis-reuse-ab-", dir=args.evidence)).resolve()
    env = dict(os.environ, HF_HUB_OFFLINE="1", LC_ALL="C")
    env.pop("METIS_MODEL_REUSE", None)
    env.pop("METIS_DIT_PROFILE", None)
    variants = ("off", "on")
    report = {"request": request, "runs": []}
    try:
        for index in range(args.rounds):
            order = variants[::1 if index % 2 == 0 else -1]
            for label in order:
                work = root / f"{index + 1}-{label}"
                work.mkdir()
                config = work / "workflow.json"
                # Keep the environment out of the comparison: the setting itself
                # turns reuse on only for the "on" run.
                config.write_text(json.dumps([
                    dict(settings, outputs=str(work), reuse_model=label == "on"),
                    request,
                ]))
                entry = dict(round=index + 1, variant=label, directory=str(work))
                report["runs"].append(entry)
                out = work / "result.mp4"
                logfile = work / "render.log"
                with logfile.open("wb") as log:
                    subprocess.run([
                        "/usr/bin/time", "-lp", args.studio.resolve(),
                        "--local-workflow", config, out,
                    ], env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
                entry.update(timings(logfile.read_text()))
                entry["load_fraction"] = (
                    round(sum(entry["dit_load_seconds"]) / entry["wall_seconds"], 3)
                    if entry["wall_seconds"] else 0
                )
                entry["decoded_hashes"] = media(out, request)
                if label == "on" and entry["reused_dit"] == 0:
                    raise ValueError(
                        "reuse was never exercised: the request needs multiple shots "
                        "or more than one window"
                    )
        report["wall_medians_seconds"] = {
            label: statistics.median(
                r["wall_seconds"] for r in report["runs"] if r["variant"] == label
            ) for label in variants
        }
        report["load_medians_seconds"] = {
            label: statistics.median(
                sum(r["dit_load_seconds"]) for r in report["runs"] if r["variant"] == label
            ) for label in variants
        }
        report["paired_decoded_matches"] = [
            a["decoded_hashes"] == b["decoded_hashes"]
            for a, b in zip(report["runs"][::2], report["runs"][1::2])
        ]
    finally:
        path = root / "report.json"
        path.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
        print(path)


if __name__ == "__main__":
    main()
