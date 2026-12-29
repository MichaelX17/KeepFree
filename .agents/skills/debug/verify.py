#!/usr/bin/env python3
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]


def run(cmd: list[str]) -> None:
    res = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    if res.returncode != 0:
        out = (res.stdout + "\n" + res.stderr).strip()
        print(f"FAIL: {' '.join(cmd)}\n{out}", file=sys.stderr)
        sys.exit(1)


def main() -> None:
    run(["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])
    run(["cargo", "test", "--workspace"])
    print("OK: debug checks passed (clippy clean, workspace tests passed)")


if __name__ == "__main__":
    main()
