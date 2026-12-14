#!/usr/bin/env python3
"""Compare two local mmh3 builds on one unchanged, timed single-video request."""
import argparse
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile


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
    return dict(wall_seconds=wall, max_rss_bytes=int(rss),
                step_seconds=values(r"^step .* in ([\d.]+) s"),
                dit_load_seconds=values(r"^loaded .* on .* in ([\d.]+) s"),
                video_decode_submit_seconds=values(r"^decoded and submitted the video .* in ([\d.]+) s"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("studio", "spec", "baseline_engine", "candidate_engine", "evidence"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--rounds", type=int, default=2)
    args = parser.parse_args()
    settings, request = json.loads(args.spec.read_text())
    options = request.get("advanced", {})
    seconds = options.get("duration_seconds")
    if (request["mode"] != "TextVideo" or seconds != 5 or request["frames"] != 120
            or options.get("post_upscale") or args.rounds < 1):
        parser.error("expected one 5-second TextVideo clip without post-upscale and at least one round")
    args.evidence.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="metis-single-ab-", dir=args.evidence)).resolve()
    env = dict(os.environ, HF_HUB_OFFLINE="1", LC_ALL="C")
    env.pop("METIS_MODEL_REUSE", None)
    env.pop("METIS_DIT_PROFILE", None)
    engines = dict(baseline=args.baseline_engine.resolve(), candidate=args.candidate_engine.resolve())
    report = {"engines": {k: str(v) for k, v in engines.items()}, "request": request, "runs": []}
    try:
        for index in range(args.rounds):
            order = list(engines)[::1 if index % 2 == 0 else -1]
            for label in order:
                work = root / f"{index + 1}-{label}"
                work.mkdir()
                config = work / "workflow.json"
                config.write_text(json.dumps([dict(settings, engine=str(engines[label]), outputs=str(work)), request]))
                entry = dict(round=index + 1, variant=label, directory=str(work))
                report["runs"].append(entry)
                out = work / "result.mp4"
                logfile = work / "render.log"
                with logfile.open("wb") as log:
                    subprocess.run(["/usr/bin/time", "-lp", args.studio.resolve(),
                                    "--local-workflow", config, out],
                                   env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
                entry.update(timings(logfile.read_text()))
                if len(entry["step_seconds"]) != request["steps"]:
                    raise ValueError("Expected exactly one sampling pass with the requested step count")
                entry["decoded_hashes"] = media(out, request)
        report["wall_medians_seconds"] = {
            label: statistics.median(r["wall_seconds"] for r in report["runs"] if r["variant"] == label)
            for label in engines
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
