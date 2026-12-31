#!/usr/bin/env python3
"""Render actual Studio components under GPUI TestWindow without a macOS window.
The upstream test-support graph pins versions incompatible with the product lock.
Resolve only in a temporary source copy; reuse compiled dependencies, not user data.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true", help="allow Cargo to fetch missing test dependencies")
    parser.add_argument("--release", action="store_true", help="use the optimized test profile")
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory(prefix="metis-gpui-") as tmp:
        work = Path(tmp)
        shutil.copytree(root / "src", work / "src")
        shutil.copy2(root / "build.rs", work)
        shutil.copy2(root / "Cargo.toml", work)
        with (work / "Cargo.toml").open("a", encoding="utf-8") as manifest:
            print('\n[dev-dependencies]\ngpui-kit = { version = "=0.9.0", features = ["test-support"] }', file=manifest)
        for name in ("native", "assets", "tests", "packaging"):
            (work / name).symlink_to(root / name, target_is_directory=True)
        cases = work / "src/ui/state/acceptance"
        shutil.copytree(root / "tests/gpui", cases)
        (cases / "workspace.rs").rename(cases / "mod.rs")
        with (work / "src/ui/state.rs").open("a", encoding="utf-8") as state:
            print("\n#[cfg(test)] mod acceptance;", file=state)
        env = dict(os.environ, METIS_STUDIO_HOME=str(work / "state"))
        if not args.fetch:
            env["CARGO_NET_OFFLINE"] = "true"
        cmd = ["cargo", "test", "--bin", "metis-h3-studio",
               "--target-dir", str(root / "target")]
        if args.release:
            cmd.append("--release")
        subprocess.run([*cmd, "--", "ui::state::acceptance::", "--test-threads=1", "--nocapture"],
                       cwd=work, env=env, check=True)


if __name__ == "__main__":
    main()
