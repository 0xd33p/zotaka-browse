# Zotaka Browse

Linux-only browser for AI agents with its own Rust engine, one sandboxed Worker per Session, a five-verb JSON protocol, a native watch window, and an MCP adapter.

> **Scope:** Project front door: what Zotaka Browse is, feature highlights, quick start, configuration, and checks; maintenance rules live in [AGENTS.md](AGENTS.md#documentation-maintenance).

## 🎯 Goal

Build the fastest, lightest, most reliable browser for AI agents on a Linux-only Rust foundation: an own engine with no GTK, WebKit, or Electron runtime, a sandboxed Worker per Session, and a native desktop window where a human watches what agents click and type.

![Rust](https://img.shields.io/badge/Rust-1.100-000?logo=rust&logoColor=white)
![V8](https://img.shields.io/badge/V8-15.8-4b8bf5?logo=v8&logoColor=white)
![egui](https://img.shields.io/badge/egui-0.38-1f6feb)
![Linux](https://img.shields.io/badge/Linux-x64%20%2B%20arm64-fcc624?logo=linux&logoColor=black)
![MCP](https://img.shields.io/badge/MCP-2025--11--25%20%2F%202026--07--28-6e7681)
![Bun](https://img.shields.io/badge/Bun-tooling-fbf0df?logo=bun)

## ✨ Features

- 🤖 **Five-verb agent protocol** — `snapshot`, `act`, `wait`, `observe`, `read` plus `find`, `screenshot`, and diagnostics; Snapshot v2 omits geometry by default (opt-in `--geometry`), deduplicates names, enforces `--max-tokens` budgets with `truncated`/`estimatedTokens`, and flags incomplete trees; one JSON message per call over the daemon Unix socket, typed errors, refs that never recycle.
- 🧠 **Own Rust engine** — `html5ever` DOM, `cssparser`/`selectors`/`stylo` cascade, `taffy` layout, `parley` text with embedded DejaVu Sans; no GTK, WebKit, or Electron.
- ⚡ **Page JavaScript** — V8 15.8 from an embedded startup snapshot, ES modules, import maps, `fetch`/XHR with POST bodies and multipart `FormData`, layout APIs, events and forms; watchdog, heap cap, typed `pageErrors`.
- 🎯 **Actions, settle, delta** — ref-based `click`/`type`/`select`/`check`/`hover`/`scroll`/`key`/`navigate`/`upload` plus ref-less `back`/`forward`/`reload`, trusted user-order input events, actionability checks, bounded Settle, `revision` + `delta`.
- 🔐 **Sandboxed workers** — one process per Session with user/PID/network namespaces, Landlock, seccomp, and cgroup v2; warm spare, crash/OOM retry, quotas.
- 🍪 **Session state** — cookie jar with SameSite, Web Storage, and single-document history; cookies and session storage survive `back`/`forward`/`reload`; with `--state-dir`, cookies and localStorage persist across Daemon restarts, and `zotaka state export`/`import` move a profile between Sessions; incognito by default.
- ⏳ **Wait and observation** — selector/text/state/networkQuiet waits with deferred `fetch()`, `observe --since`, Markdown `read`, `find`, bounded console/network/download logs.
- 🖼️ **Screenshots** — `1280×800` PNG via `tiny-skia`, annotated refs, images fetched only during screenshot; agent verbs never paint.
- 🪟 **Watch window** — `zotaka-app` Session list, rendered viewport, action timeline, and highlight; auto-starts the daemon.
- 🔌 **MCP adapter** — `zotaka-mcp` over stdio and Streamable HTTP with six browser tools (including `browser_find` and Snapshot options), `structuredContent`, a per-request Session header, and a tool selector.
- 📦 **Packaging** — tarball, `.deb`, and AppImage with desktop entry and icons; clean Ubuntu 24.04 install verified on X11; installed size 67.29 MiB over the 30 MiB budget.
- 📊 **Benchmark harness** — pinned `chrome-headless-shell`, cold and warm series, PSS, throughput, machine spec in every result.
- ✅ **Quality gates** — fmt, clippy, 266 tests plus soak, 40 bench tests, packaging verification, Commitlint and Rust CI.

## 🧱 Tech stack

- **Language:** Rust 1.100.1 (edition 2024), eight-crate workspace
- **Engine:** `html5ever`, `cssparser`, `selectors`, `stylo`, `taffy`, `parley`, `accesskit`
- **JavaScript:** V8 15.8 (`v8` 158.1.0) with a build-time startup snapshot
- **Daemon:** Unix socket, `reqwest` + `rustls`, namespaces, Landlock, seccomp-bpf, cgroup v2
- **Rendering:** `tiny-skia`, `ab_glyph`, `base64`
- **Desktop app:** eframe/egui 0.38.1, `wgpu`, Wayland and X11
- **MCP:** `zotaka-mcp` stdio JSON-RPC and Streamable HTTP
- **Packaging:** bash, `dpkg-deb`, `appimagetool` 1.9.1, `type2-runtime`
- **Tooling:** Bun, Lefthook, Commitlint, GitHub Actions, Python bench harness

## 🚀 Quick start

### Requirements

- Linux x64 or arm64 (X11 or Wayland for the window); x86_64 verified on Linux Mint 22.3 / Ubuntu 24.04
- Rust stable 1.100.1 through `rust-toolchain.toml` with `clippy` and `rustfmt`
- Bun (commit-message tooling only)
- Python 3 (benchmark harness)
- Docker (optional, for clean-container install checks)
- User namespaces, Landlock, seccomp, and cgroup v2 delegation for the full Worker sandbox; where namespaces are unavailable the Worker runs with Landlock, seccomp, and cgroup and records the degradation in `session.status`

### 1. Build the workspace

```sh
cargo build --release
```

The first build downloads the prebuilt V8 static archive for the pinned `v8` crate from GitHub releases and generates the embedded startup snapshot; allow several minutes on a cold cache. Set `V8_FROM_SOURCE=1` to build V8 from source instead. Binaries land in `target/release/`: `zotakad`, `zotaka-worker`, `zotaka`, `zotaka-app`, and `zotaka-mcp`.

### 2. Serve a fixture and drive a Session

Start a local fixture server from the repository root:

```sh
python3 -m http.server 8000 --bind 127.0.0.1 --directory crates/zotaka-daemon/tests/fixtures
```

In a second terminal:

```sh
./target/release/zotaka open http://127.0.0.1:8000/fixture.html
./target/release/zotaka snapshot
./target/release/zotaka snapshot --geometry
./target/release/zotaka snapshot --max-tokens 1000
./target/release/zotaka act '[{"op":"type","ref":"e9","args":{"text":"agent@example.test"}}]'
./target/release/zotaka read --extract markdown
./target/release/zotaka screenshot --annotate --out shot.png
./target/release/zotaka daemon stop
```

`zotaka` auto-starts `zotakad` next to it when the socket is missing (`ZOTAKA_DAEMON_BIN` overrides the binary; `--socket` or `ZOTAKA_SOCKET` overrides the default `$XDG_RUNTIME_DIR/zotaka/zotakad.sock`). Each Session is a fresh incognito context, and `--session ID` picks one explicitly; otherwise the last opened Session is used. Add `--json` to any command for the typed protocol result. Start `zotakad --state-dir DIR` explicitly when Sessions should persist cookies and localStorage; `zotaka state export --out profile.json` and `zotaka state import profile.json --session ID` move that state between Sessions.

### 3. Watch a Session

```sh
./target/release/zotaka-app
```

The window auto-starts the daemon if needed, lists live Sessions, renders the selected Session's page, and shows the action timeline and last-action highlight. `--session ID` preselects a Session and `--socket PATH` points it at another daemon.

### 4. Expose MCP tools

```sh
./target/release/zotaka-mcp
./target/release/zotaka-mcp --http 127.0.0.1:8787
./target/release/zotaka-mcp --tools browser_snapshot,browser_act
```

The default transport is stdio with logs on stderr; `--http` serves Streamable HTTP on `/mcp` for loopback hosts. `ZOTAKA_MCP_TOOLS` sets the default tool subset when `--tools` is absent.

### 5. Build packages

```sh
packaging/build.sh
packaging/verify.sh
```

Artifacts are written under the gitignored `.dist/`: `zotaka-0.1.0-x86_64.tar.gz`, `zotaka-browse_0.1.0_amd64.deb`, and `zotaka-0.1.0-x86_64.AppImage`. `packaging/verify.sh` validates contents, control fields, dependencies, and the desktop entry, and reports sizes against the 30 MiB install budget. Layout, dependencies, and tool pins live in [Deployment & Infrastructure](docs/ARCHITECTURE.md#6-deployment--infrastructure).

## ⚙️ Configuration

Daemon flags (`zotakad --help`):

| Flag | Purpose | Default |
| --- | --- | --- |
| `--socket PATH` | Unix socket path (also `ZOTAKA_SOCKET`) | `$XDG_RUNTIME_DIR/zotaka/zotakad.sock` |
| `--max-tabs N` | Tabs per Session | `8` |
| `--idle-timeout-ms N` | Idle Session reap timeout | `300000` |
| `--memory-max-bytes N` | cgroup `memory.max` per Worker | `268435456` (256 MiB) |
| `--disk-max-bytes N` | Per-Session fetched, stored, and uploaded bytes quota | `67108864` (64 MiB) |
| `--upload-max-file-bytes N` | Per-file upload cap | `8388608` (8 MiB) |
| `--max-request-body-bytes N` | Fetch/XHR and form request body cap | `16777216` (16 MiB) |
| `--warm-spares N` | Pre-spawned Workers | `1` |
| `--pids-max N` | cgroup `pids.max` (Worker has three threads) | `4` |
| `--script-timeout-ms N` | Script, module, timer, and lifecycle watchdog deadline | `1000` |
| `--js-heap-max-bytes N` | V8 heap cap | `67108864` (64 MiB) |
| `--settle-quiet-ms N` | Settle quiet window after actions | `25` |
| `--settle-timeout-ms N` | Settle bound | `5000` |
| `--wait-timeout-ms N` | Default `wait` bound | `5000` |
| `--wait-poll-ms N` | `wait` poll interval | `25` |
| `--state-dir PATH` | Save and load Session cookies and localStorage as `<session>.json` (0600) on reap, close, stop, and Session creation; unset keeps sessions incognito with no reads or writes | unset |
| `--accept-language VALUE` | Default `Accept-Language` request header | `en-US,en;q=0.9` |

Environment variables:

| Variable | Purpose | Default |
| --- | --- | --- |
| `ZOTAKA_SOCKET` | Default daemon socket for CLI, app, and MCP | `$XDG_RUNTIME_DIR/zotaka/zotakad.sock` |
| `ZOTAKA_DAEMON_BIN` | Daemon binary the CLI and app auto-start | `zotakad` beside the caller |
| `ZOTAKA_WORKER_BIN` | Worker binary the daemon spawns | `zotaka-worker` beside `zotakad` |
| `ZOTAKA_MCP_TOOLS` | Default MCP tool subset | all six tools |
| `V8_FROM_SOURCE` | Build V8 from source instead of the prebuilt archive | unset |
| `ZOTAKA_VERSION`, `ZOTAKA_PROFILE`, `DIST_DIR`, `CARGO_TARGET_DIR` | Packaging overrides | `Cargo.toml` version, `dist`, `.dist`, `target` |
| `ZOTAKA_APPIMAGETOOL`, `ZOTAKA_APPIMAGE_RUNTIME` | Override pinned AppImage tools | downloaded with sha256 verification into `.dist/tools` |
| `SOURCE_DATE_EPOCH` | Reproducible packaging timestamp | `1767225600` (2026-01-01) |

## 🧪 Checks and acceptance

Commit tooling, from the repository root:

```sh
bun install
bunx lefthook install
```

Rust checks, in the order CI runs them:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

The manual soak runs separately and is ignored by default:

```sh
cargo test -p zotaka-daemon --test soak -- --ignored --nocapture
```

Benchmark harness, from the repository root (never run in shared CI):

```sh
./bench --download
./bench --json --runs 5 --out benches/results/baseline-2026-12-30.json
python3 -m unittest discover -s benches/tests -v
```

`./bench --download` fetches and checksum-verifies the pinned `chrome-headless-shell` under the gitignored `benches/downloads/`; `cargo build --release` provides the `zotaka` binaries for the zotaka columns, and missing binaries are recorded as unavailable rather than failing the chrome baseline.

Feature-by-feature acceptance lives in [docs/FEATURES.md](docs/FEATURES.md); each row says what to do and what must happen.

## 🚧 Status

M1 is implemented and verified ticket by ticket, with these published shortfalls and gaps:

- Installed size is 67.29 MiB against the 30 MiB budget, dominated by the 53.07 MiB static-V8 Worker; release binaries total 101.50 MiB and distribution-profile binaries 67.28 MiB ([Architecture §9](docs/ARCHITECTURE.md#9-roadmap--budgets)).
- The one-run mini benchmark trails Chrome on static throughput (47 vs 69 pages/s) and sits above the 20 MB idle PSS p50 target (24.6–27.9 MiB); pinned-host baseline still open.
- Wayland visual verification is blocked on the development host (no Wayland compositor); both Wayland and X11 backends build, and X11 is verified on the host, clean Ubuntu 24.04 `.deb`, tarball, and AppImage.
- Remaining ❌/🟡 rows in [docs/FEATURES.md](docs/FEATURES.md) are not built yet: shadow DOM and `MutationObserver`, `zotaka watch` CLI, CDP endpoint, WPT/differential/fuzzing.

## 📚 Documentation

| Document | Contents |
| --- | --- |
| [docs/FEATURES.md](docs/FEATURES.md) | Feature-by-feature acceptance checklist and current status |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | System architecture, protocol contract, operations, security, performance budgets, and domain language |
| [docs/research/](docs/research) | Dated research reports with sources |
| [AGENTS.md](AGENTS.md) | Agent working rules, commands, and documentation routing |
