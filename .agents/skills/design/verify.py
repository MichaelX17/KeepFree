#!/usr/bin/env python3
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
APP_SRC = ROOT / "crates/keepfree-app/src"
STOCK_VISUALS_RE = re.compile(r"\bVisuals::(?:dark|light)\s*\(")


def fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)
    sys.exit(1)


def main() -> None:
    main_rs = APP_SRC / "main.rs"
    theme_rs = APP_SRC / "theme.rs"
    for req in (main_rs, theme_rs):
        if not req.is_file():
            fail(f"missing {req.relative_to(ROOT)}")

    if "theme::apply_theme(" not in main_rs.read_text(encoding="utf-8"):
        fail("main.rs does not call theme::apply_theme")
    if "pub fn apply_theme(" not in theme_rs.read_text(encoding="utf-8"):
        fail("theme.rs missing pub fn apply_theme")

    for path in sorted(APP_SRC.rglob("*.rs")):
        rel = path.relative_to(APP_SRC).as_posix()
        if rel == "theme.rs" or rel.startswith("theme/"):
            continue
        if STOCK_VISUALS_RE.search(path.read_text(encoding="utf-8")):
            fail(f"stock Visuals::dark/light used outside theme module: {path.relative_to(ROOT)}")

    print("OK: design checks passed (custom theme enforced, no stock Visuals)")


if __name__ == "__main__":
    main()
