#!/usr/bin/env python3
"""Render actual Studio components under GPUI TestWindow without a macOS window.
The upstream test-support graph pins versions incompatible with the product lock.
Resolve only in a temporary source copy; reuse compiled dependencies, not user data.
"""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

from gpui_workspace import BIN, GPUI_TESTS, check_tests, prepare_workspace


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true", help="allow Cargo to fetch missing test dependencies")
    parser.add_argument("--release", action="store_true", help="use the optimized test profile")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory(prefix="metis-gpui-") as tmp:
        work = Path(tmp)
        prepare_workspace(root, work)
        env = dict(os.environ, METIS_STUDIO_HOME=str(work / "state"))
        if not args.fetch:
            env["CARGO_NET_OFFLINE"] = "true"
        cmd = ["cargo", "test", "--bin", BIN,
               "--target-dir", str(root / "target")]
        if args.release:
            cmd.append("--release")
        cmd.extend(["--", "--exact", "--test-threads=1", "--nocapture", "--color=never", *GPUI_TESTS])
        summaries = []
        with subprocess.Popen(cmd, cwd=work, env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, encoding="utf-8", errors="replace") as proc:
            for line in proc.stdout:
                print(line, end="", flush=True)
                if line.startswith("test result:"):
                    summaries.append(line)
        if proc.returncode:
            raise SystemExit(proc.returncode)
        try:
            check_tests("".join(summaries), len(GPUI_TESTS))
        except RuntimeError as exc:
            raise SystemExit(str(exc)) from exc


if __name__ == "__main__":
    main()
