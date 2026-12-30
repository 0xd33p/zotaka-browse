# AGENTS.md

## Goal

Build Zotaka Browse on a Linux-only Rust foundation: the fastest, lightest, most reliable browser for AI agents, with its own engine and a native desktop window where a human watches what agents click and type. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## General rules

- English is the primary language in all code.
- Respond to the user in their language.
- Before editing a file, understand its format/pattern to keep content consistent.
- When writing code, name the same concept consistently across every slice and layer (domain, API, UI, tests) using the domain language in `docs/ARCHITECTURE.md`.
- When you see a diff of a `.md` file in another language, rewrite it in English.
- Commit messages must follow `<icon> <action> <result> <related>` in sentence case (capitalize only the first word after the icon; keep proper nouns as-is) with an icon from `commitlint.config.ts` and at most 60 characters.
- Never bypass git hooks with `--no-verify` or `LEFTHOOK=0`; fix the reported lint error instead.
- End every working session with a brief overall progress report when next steps remain: completed work, verification, and remaining tickets or next move.

## Repository layout

- **Linux only** (x64 + arm64, Wayland + X11). No Windows/macOS code paths, no GTK/WebKit/Electron runtime.
- The Rust workspace (`crates/zotaka-*`: protocol, core, js, daemon, worker, cli, app, mcp) builds `zotakad`, `zotaka-worker`, `zotaka`, `zotaka-app`, and `zotaka-mcp`; the root `bench` executable and `benches/` directory hold the benchmark launcher, fixtures, pinned-engine download, budgets and recorded results.
- `docs/ARCHITECTURE.md` holds the architecture, protocol contract, performance budgets, roadmap, and domain language. `docs/FEATURES.md` holds the acceptance checklist. `docs/research/` holds the dated research reports the architecture cites.
- Root `package.json`, `bun.lock`, `lefthook.yml`, and `commitlint.config.ts` hold commit-message tooling.

## Documentation

- [README.md](README.md) — project front door: feature highlights, quick start, configuration, and checks.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — architecture, protocol contract, performance budgets, roadmap, and domain language.
- [docs/FEATURES.md](docs/FEATURES.md) — feature-by-feature acceptance checklist and current status.
- [docs/research/](docs/research) — dated research reports (engine landscape, competitors, architecture/reliability, performance budgets, Linux GUI shell).

### Documentation maintenance

- **No new Markdown files unless requested.** Do not create a new `.md` file on your own. If content seems to need its own file, propose the file and its scope to the user first.
- **One document, one scope.** Write only what the document owns; route everything else to the owning document.
- **Link, do not duplicate.** A fact has one owner; link to it instead of copying it. Update the owner when the fact changes and remove stale statements in the same change.
- **Keep it short and scannable.** Lead with purpose and scope, prefer tables, bullets, and short paragraphs, and avoid changelogs, implementation dumps, and repetition.

| Document | Owns |
| --- | --- |
| `README.md` | Project front door: value, feature highlights, quick start, configuration, checks, doc links |
| `docs/ARCHITECTURE.md` | System architecture, protocol contract, operations, security, performance budgets, domain language, durable decisions |
| `docs/FEATURES.md` | Feature-by-feature acceptance checklist and current status |
| `docs/research/*.md` | Dated research reports with sources |
| `docs/agents/*.md` | Issue-tracker, triage-label, and domain workflow instructions for agents |
| `AGENTS.md` | Agent working rules, commands, and documentation routing |

## Commands

Commit tooling, from the repository root:

```sh
bun install
bunx lefthook install
```

`lefthook` runs `commitlint --edit` on every commit message; CI runs `commitlint` over the full range in `.github/workflows/commitlint.yml`. Rust checks run in this order locally and in `.github/workflows/rust.yml`:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

Do not bypass `rust-toolchain.toml`. The first Rust build downloads the prebuilt V8 static archive for the pinned `v8` crate from GitHub releases, links it into `zotaka-worker` and the snapshot builder in `zotaka-js`, and generates the embedded V8 startup snapshot; allow several minutes on a cold cache.

Bench harness, from the repository root (never run in shared CI):

```sh
./bench --download
./bench --json --runs 5 --out benches/results/baseline-2026-12-30.json
python3 -m unittest discover -s benches/tests -v
```

`./bench --download` fetches and checksum-verifies the pinned `chrome-headless-shell` under the gitignored `benches/downloads/`. `cargo build --release` provides the `zotaka` binaries for the zotaka columns; missing binaries are recorded as unavailable rather than failing the chrome baseline.

Packaging, from the repository root (writes the tarball, `.deb`, and AppImage under the gitignored `.dist/`):

```sh
packaging/build.sh
packaging/verify.sh
```

`packaging/build.sh` builds the distribution binaries and writes the tarball, `.deb`, and AppImage; `packaging/verify.sh` validates the artifacts and reports sizes against the 30 MiB install budget. Tool pins, artifact layout, and dependencies live in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#6-deployment--infrastructure).

## GitHub workflow

- Work on a branch and open a pull request to `main`.
- Run the relevant checks before pushing; PRs must pass `Commitlint`.
- Merge with rebase so every commit keeps a compliant commitlint header. Never squash or create a merge commit with a non-compliant message.
- Reference `Closes #<n>` in the PR body; after merge, comment the result and verify or close the issue as described in `docs/agents/issue-tracker.md`.

## Local cleanup

- When you finish local work, stop anything you started: dev servers, daemons, workers, watchers, and background processes. Leave shared or externally managed services alone, and confirm nothing you started is still running.

## Agent skills

### Issue tracker

Issues and specs live in GitHub Issues and are managed with `gh`. See `docs/agents/issue-tracker.md`.

### Triage labels

The five default triage labels are configured: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: `docs/ARCHITECTURE.md` holds the current system shape and domain language; `docs/adr/` holds qualifying decisions when needed. See `docs/agents/domain.md`.
