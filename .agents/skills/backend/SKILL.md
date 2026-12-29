---
name: backend
description: Core domain, SQLite WAL persistence, Steam/GOG clients, and keepfree-login helper workflow and verification.
---

# Backend Skill

Core domain, SQLite persistence, Steam/GOG clients, and `keepfree-login` helper workflow.

## Scope

- `crates/keepfree-core/src/**`
- `crates/keepfree-login/src/**`

## Invariants

- Ask the user before altering SQLite tables or columns in `crates/keepfree-core/src/db.rs`.
- Preserve SQLite WAL mode (`PRAGMA journal_mode = WAL;`) and idempotent `CREATE TABLE IF NOT EXISTS` migrations.
- Never print or log OAuth tokens, cookies, or session secrets (`access_token`, `refresh_token`).
- Keep `keepfree-core` free of `egui`/`eframe` dependencies; keep `keepfree-login` standalone and co-locatable next to `keepfree`.
- Update `docs/ARCHITECTURE_MAP.md` if modules, tables, or external deps change.

## Verify

Run:
```bash
python3 .agents/skills/backend/verify.py
```
Expected output:
`OK: backend checks passed (core/login compile, schema & secret guards clean)`
