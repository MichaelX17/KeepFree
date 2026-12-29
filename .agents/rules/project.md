# Project Rules

Mandatory invariants for all AI agents in this repository. Hard cap: 80 lines.

## Production Safety

- **No `rm` on repo or user data**: Never run `rm -rf` or delete files without explicit user approval. Move deprecated files to an archive or ask first.
- **Backup before destructive ops**: Before DB migrations, schema alterations, or bulk rewrites, create a backup copy (e.g. SQLite `.bak` or git commit/stash).
- **Ask before schema changes**: Never alter `crates/keepfree-core/src/db.rs` tables or columns without explicit user confirmation.
- **Protect secrets**: Never print, log, or commit GOG/Steam OAuth tokens, cookies, or session secrets.

## Token Rules

- **Never restate the prompt** or repeat instructions back to the user.
- **Never re-output file contents** already present in context.
- **Summarize diffs**; do not paste raw diffs unless the user explicitly asks.
- **Do not re-read files** already summarized in `docs/STATUS.md` or `docs/ARCHITECTURE_MAP.md` unless editing them.
- **Append-only `STATUS.md`**: Append dated decisions/handoffs and prune entries >30 days old; stay <=150 lines.
- **Response length cap**: If a reply would exceed ~400 lines, stop, split it into parts, and ask before continuing.
- **No filler**: Avoid boilerplate prose and redundant summaries.

## Git & Concurrency

- Check `git status` before editing shared files (`docs/STATUS.md`, `docs/BACKLOG.md`, `Cargo.toml`).
- Follow the `docs/BACKLOG.md` claim protocol in `docs/AI_WORKFLOW.md` so two AIs never edit the same task or overwrite each other's state.
- Never force-push or push directly to `main`/`production` without explicit user approval.
