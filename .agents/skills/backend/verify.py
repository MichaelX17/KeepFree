#!/usr/bin/env python3
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
DB_FILE = ROOT / "crates/keepfree-core/src/db.rs"
SECRET_LOG_RE = re.compile(r"\b(?:println|eprintln|dbg)!\s*\([^)]*(?:access_token|refresh_token)")


def fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)
    sys.exit(1)


def main() -> None:
    if not DB_FILE.is_file():
        fail(f"missing {DB_FILE.relative_to(ROOT)}")

    db_text = DB_FILE.read_text(encoding="utf-8")
    if "PRAGMA journal_mode = WAL;" not in db_text:
        fail("db.rs missing WAL pragma")

    for crate in ("crates/keepfree-core/src", "crates/keepfree-login/src"):
        base = ROOT / crate
        for path in sorted(base.rglob("*.rs")):
            text = path.read_text(encoding="utf-8")
            if SECRET_LOG_RE.search(text):
                fail(f"potential secret log in {path.relative_to(ROOT)}")

    res = subprocess.run(
        ["cargo", "check", "-p", "keepfree-core", "-p", "keepfree-login"],
        cwd=ROOT,
        capture_output=True,
        text=True,
    )
    if res.returncode != 0:
        fail(f"cargo check failed:\n{res.stderr.strip()}")

    print("OK: backend checks passed (core/login compile, schema & secret guards clean)")


if __name__ == "__main__":
    main()
