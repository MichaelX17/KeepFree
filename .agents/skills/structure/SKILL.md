---
name: structure
description: Maintains the low-token multi-AI harness, doc line budgets, entry aliases, and <=3-hop navigation.
---

# Structure Skill

Maintains the low-token multi-AI harness, doc line budgets, entry aliases, and <=3-hop navigation.

## Scope

- `AGENTS.md`, `CLAUDE.md`, `.cursorrules`, `.clinerules`, `.github/copilot-instructions.md`
- `docs/{STATUS,ARCHITECTURE_MAP,AI_WORKFLOW,BACKLOG}.md`
- `.agents/rules/*.md`, `.agents/skills/{backend,design,structure,debug}/SKILL.md`

## Invariants

- Enforce strict line budgets: `AGENTS.md` <=60, aliases <=5, `STATUS.md` <=150, `ARCHITECTURE_MAP.md` <=200, `AI_WORKFLOW.md` <=120, `BACKLOG.md` <=150, `project.md` <=80, `SKILL.md` <=50.
- Keep all required headings intact so any AI can parse state deterministically.
- Every harness doc, rule, and skill must remain reachable from `AGENTS.md` in <=3 hops.
- Run `verify.py` at the end of every session after updating `docs/STATUS.md` or `docs/BACKLOG.md`.

## Verify

Run:
```bash
python3 .agents/skills/structure/verify.py
```
Expected output:
`OK: structure checks passed (budgets, headings, aliases, <=3 hops)`
