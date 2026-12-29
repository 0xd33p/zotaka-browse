# Domain Docs

How the engineering skills consume and update this repo's domain documentation.

## Before exploring, read these

- **`docs/ARCHITECTURE.md`**: the current system shape, protocol contract, durable decisions, performance budgets, and the domain language.
- **`docs/adr/`**: read ADRs that touch the area you're about to work in.

Do not create a separate `GLOSSARY.md`. Resolved domain terms belong in the domain language of `docs/ARCHITECTURE.md`.

## File structure

Single-context repo:

```
/
├── docs/
│   ├── ARCHITECTURE.md
│   ├── FEATURES.md
│   ├── research/
│   └── adr/                  ← only when a decision qualifies for an ADR
├── crates/                   ← Phase 0 onward
└── bench/                    ← Phase 0 onward
```

## `docs/ARCHITECTURE.md` stays lean

Record only what is important, durable, and non-obvious enough to change how someone understands or changes the system. Update, merge, or delete entries as facts change; never grow it into a changelog, scratch pad, or specification. Feature behaviour belongs in issues and specs.

- **Domain language**: when a term is resolved, add it here immediately. One or two sentences; define what the term is; list synonyms to avoid; no implementation details.
- **System shape**: the few structural facts that are hard to infer from a quick look at the code.
- **Decisions**: durable decisions that are not worth a separate ADR. An ADR is warranted only when a decision is hard to reverse, surprising without context, and the result of a real trade-off.

## Use the domain language

When output names a domain concept (an issue title, a spec, a test name, an API field), use the term defined in `docs/ARCHITECTURE.md`. Do not drift to synonyms the glossary explicitly avoids.

If a needed concept is not in the domain language yet, either it is invented language the project does not use (reconsider) or there is a real gap to resolve with the user.
