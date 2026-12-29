---
name: debug
description: Workspace build, clippy -D warnings, cargo test, and keepfree-login helper diagnostic workflow.
---

# Debug Skill

Workspace build, clippy, unit test, and `keepfree-login` diagnostic workflow.

## Scope

- Full Cargo workspace (`keepfree-app`, `keepfree-core`, `keepfree-login`)

## Steps

1. Reproduce with minimal scope (`cargo test -p <crate> <test_name>`).
2. Run clippy across all targets with `-D warnings` before fixing warnings.
3. For login/OAuth failures, confirm `keepfree-login` binary is built and co-located next to `keepfree`, in `helpers/`, or on `PATH`.
4. Never suppress warnings with `#[allow(...)]` unless justified in a one-line comment.

## Verify

Run:
```bash
python3 .agents/skills/debug/verify.py
```
Expected output:
`OK: debug checks passed (clippy clean, workspace tests passed)`
