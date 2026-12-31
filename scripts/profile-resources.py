#!/usr/bin/env python3
"""macOS: time a foreground benchmark, sampling system-wide Metal counters separately."""
import json
import os
import plistlib
import re
import statistics
import subprocess
import sys
import tempfile
import time


def gpu_sample():
    try:
        data = subprocess.check_output(["/usr/sbin/ioreg", "-a", "-r", "-c", "IOAccelerator"],
                                       timeout=2, stderr=subprocess.DEVNULL)
        devices = [item.get("PerformanceStatistics", {}) for item in plistlib.loads(data)]
    except (OSError, ValueError, plistlib.InvalidFileException, subprocess.SubprocessError):
        return {}
    # Do not guess which accelerator ran the workload on a multi-GPU Mac.
    return devices[0] if len(devices) == 1 else {}


def main(args):
    if not args:
        sys.exit("usage: python3 scripts/profile-resources.py COMMAND [ARGS ...]")
    samples = []
    with tempfile.TemporaryDirectory(prefix="metis-profile-") as tmp:
        stats = os.path.join(tmp, "time.txt")
        before = gpu_sample()
        start = time.monotonic()
        with subprocess.Popen(["/usr/bin/time", "-lp", "-o", stats, *args],
                              env=dict(os.environ, LC_ALL="C")) as process:
            while True:
                try:
                    process.wait(timeout=0.2)
                    break
                except subprocess.TimeoutExpired:
                    samples.append(gpu_sample())
        wall = time.monotonic() - start
        with open(stats, encoding="utf-8") as stream:
            raw = stream.read()
    report = {"event": "metis_resources", "wall_seconds": round(wall, 4),
              "exit": process.returncode, "gpu_scope": "system-wide, not process attribution"}
    for field, pattern in (("user_seconds", r"^user +([0-9.]+)"),
                           ("system_seconds", r"^sys +([0-9.]+)"),
                           ("peak_rss_bytes", r"^ *([0-9]+) +maximum resident set size")):
        match = re.search(pattern, raw, re.MULTILINE)
        if match:
            report[field] = float(match[1]) if "seconds" in field else int(match[1])
    for key, name in (("Device Utilization %", "gpu_percent"),
                      ("In use system memory", "gpu_memory_bytes")):
        values = [sample[key] for sample in samples if key in sample]
        if values:
            report[name] = dict(before=before.get(key), samples=len(values),
                                median=statistics.median(values), peak=max(values))
    print(json.dumps(report), file=sys.stderr, flush=True)
    return process.returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
