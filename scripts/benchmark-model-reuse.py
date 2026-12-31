#!/usr/bin/env python3
"""Compare one multi-shot or windowed local request with and without DiT reuse."""
import argparse
import json
import os
import re
import statistics
import subprocess
import tempfile
import time
from pathlib import Path


def media(path, request):
    streams = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", path,
    ]))["streams"]
    video, = (s for s in streams if s["codec_type"] == "video")
    audio, = (s for s in streams if s["codec_type"] == "audio")
    expected = (request["width"], request["height"], request["frames"], "24/1")
    actual = (video["width"], video["height"], int(video["nb_read_frames"]), video["avg_frame_rate"])
    seconds = request["frames"] / 24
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
                dit_load_seconds=loads, dit_load_count=len(loads),
                reused_dit=log.count("Metis local session: reused DiT"))


def summary(runs):
    medians = {}
    for key in ("wall_seconds", "max_rss_bytes", "dit_load_count", "reused_dit"):
        medians[key] = {
            label: statistics.median(r[key] for r in runs if r["variant"] == label)
            for label in ("off", "on")
        }
    return medians


def tiny_benchmark(engine, short, joint, packet, evidence, rounds):
    """Time the engine directly with tiny weights and precomputed context."""
    evidence.mkdir(parents=True, exist_ok=True)
    root = Path(tempfile.mkdtemp(prefix="metis-tiny-reuse-", dir=evidence)).resolve()
    env = dict(os.environ, HF_HUB_OFFLINE="1", LC_ALL="C")
    env.pop("METIS_SESSION_SOCK", None)
    env.pop("METIS_DIT_PROFILE", None)
    env.pop("METIS_MODEL_REUSE", None)
    report = {
        "scope": "64x64, two steps, precomputed context, tiny/synthetic weights; direct Metal engine. "
                 "Off: fresh process per request; on: one fresh process per pair. "
                 "OS caches are not flushed. Excludes the Studio queue and socket proxy.",
        "rss_scope": "Maximum of sequential mmh3 process peaks, bytes from macOS time -lp. "
                     "Not aggregate system or GPU memory.",
        "scenarios": {},
    }
    path = root / "report.json"
    try:
        for case, shots in (("short", [short, short]), ("joint", [joint, joint]),
                            ("mixed", [short, joint])):
            runs = []
            report["scenarios"][case] = result = {"runs": runs}
            for index in range(rounds):
                order = ("off", "on") if index % 2 == 0 else ("on", "off")
                for variant in order:
                    work = root / f"{case}-{index + 1}-{variant}"
                    work.mkdir()
                    outputs = [work / f"shot-{i}.mp4" for i in range(len(shots))]
                    args = []
                    for shot, output in zip(shots, outputs):
                        argv = shot.copy()
                        argv[argv.index("--out") + 1] = output
                        args.append(argv)
                    if variant == "on":
                        commands = [(["metis-local-session-v1"], b"".join(map(packet, args)))]
                    else:
                        commands = [(["generate", *shot], None) for shot in args]
                    measurements = []
                    actual = []
                    start = time.monotonic()
                    for i, (command, payload) in enumerate(commands):
                        logfile = work / f"engine-{i}.log"
                        with logfile.open("wb") as log:
                            subprocess.run(["/usr/bin/time", "-lp", engine, *map(str, command)],
                                           input=payload, env=env, stdout=log,
                                           stderr=subprocess.STDOUT, check=True)
                        log_text = logfile.read_text()
                        actual.extend(list(match) for match in re.findall(
                            r"^64×64, ([0-9]+) frames .*?, ([0-9]+) steps, seed ([0-9]+)$",
                            log_text, re.MULTILINE))
                        lines = log_text.splitlines()
                        completed = lines.count("METIS_LOCAL_OK_V1")
                        if variant == "on" and (lines[:1] != ["METIS_LOCAL_SESSION_V1"]
                                                or completed != len(args)):
                            raise ValueError(f"Incomplete session responses: {logfile}")
                        measurements.append(dict(timings(log_text), session_acks=completed))
                    wall = time.monotonic() - start
                    expected = [[str(shot[shot.index(flag) + 1]) for flag in ("--frames", "--steps", "--seed")]
                                for shot in args]
                    if actual != expected:
                        raise ValueError(f"Unexpected frames/steps/seed: {actual} != {expected} in {work}")
                    hashes = [
                        media(output, dict(width=64, height=64, frames=shot[shot.index("--frames") + 1]))
                        for shot, output in zip(args, outputs)
                    ]
                    runs.append(dict(round=index + 1, variant=variant, wall_seconds=wall,
                                     requests=[list(map(str, shot)) for shot in args],
                                     processes=measurements, decoded_hashes=hashes,
                                     max_rss_bytes=max(m["max_rss_bytes"] for m in measurements),
                                     dit_load_count=sum(m["dit_load_count"] for m in measurements),
                                     reused_dit=sum(m["reused_dit"] for m in measurements)))
            result["medians"] = summary(runs)
            result["paired_decoded_matches"] = [
                a["decoded_hashes"] == b["decoded_hashes"] for a, b in zip(runs[::2], runs[1::2])
            ]
            if not all(result["paired_decoded_matches"]):
                raise ValueError(f"Decoded audio/video mismatch: {case}")
            # Low-memory hosts may deliberately skip DiT retention despite a valid session.
            result["all_pairs_reused_dit"] = all(
                r["dit_load_count"] == (1 if r["variant"] == "on" else 2)
                and r["reused_dit"] == (1 if r["variant"] == "on" else 0) for r in runs
            )
    finally:
        path.write_text(json.dumps(report, indent=2) + "\n")
        print(path, flush=True)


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
    env.pop("METIS_SESSION_SOCK", None)
    env.pop("METIS_MODEL_REUSE", None)
    env.pop("METIS_DIT_PROFILE", None)
    variants = ("off", "on")
    report = {"request": request, "runs": [],
              "rss_scope": "macOS time -lp maximum resident set size in bytes for the workflow. "
                           "Not an aggregate of simultaneous processes or GPU memory."}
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
        report["medians"] = summary(report["runs"])
        report["wall_medians_seconds"] = report["medians"]["wall_seconds"]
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
