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

| Area | What you get |
| --- | --- |
| 🤖 Agent protocol | Five agent verbs (`snapshot`, `act`, `wait`, `observe`, `read`) plus `find`, `screenshot`, `console`, `network`, `download`, `cookies`, `storage`, and admin verbs over one JSON message per call on the daemon Unix socket; typed errors with `code`, `message`, `retryable`, `session`, `generation` and optional `retry_after`, `state`, or `pendingRequests`; refs `eN` never recycle across navigation or Worker respawn and fail typed as `stale_ref`, `covered`, `disabled`, or `malformed_request` |
| 🧠 Own Rust engine | `html5ever` parse into an arena DOM, `cssparser`/`selectors`/`stylo` cascade, `taffy` layout, `parley` text with an embedded DejaVu Sans face, `accesskit` snapshot base; fixed `1280×800` viewport; no GTK, WebKit, or Electron runtime |
| ⚡ Page JavaScript | V8 15.8 through the pinned `v8` crate from an embedded build-time startup snapshot, one isolate per Page and a fresh context per navigation; timers and microtasks; ES modules, import maps, `import.meta`, `fetch`/XHR/`AbortController` through the daemon broker; layout APIs, `ResizeObserver`, `IntersectionObserver`, `requestAnimationFrame`, `matchMedia`; DOM events, form controls, and GET form submission; script watchdog (`--script-timeout-ms`), heap cap (`--js-heap-max-bytes`), and typed `pageErrors` (`exception`, `syntax_error`, `timeout`, `heap_limit`, `network`, `unsupported`) |
| 🎯 Actions, settle, delta | `click`, `type`, `select`, `check`, `hover`, `scroll`, `key`, `navigate` by ref; actionability checks before dispatch; bounded Settle after every action (quiet window 25 ms, timeout 5000 ms) returning `settled` and `pendingRequests`; `revision` with bounded `delta` diffs; batches stop on the first error with the reached state in `error.state` |
| 🔐 Isolation and sandbox | One Worker process per Session under user, PID, and network namespaces (`clone(CLONE_NEWUSER\|CLONE_NEWPID\|CLONE_NEWNET)`), Landlock with an empty filesystem allowlist, a seccomp-bpf denylist, and a cgroup v2 leaf (`memory.max`, `pids.max`, `memory.swap.max=0`); warm spare pool; crash or OOM returns retryable `worker_crashed` with `retry_after` and the next request respawns; tab, idle, memory, and disk quotas; ignored 1000-session soak test |
| 🍪 Session state | Per-Session cookie jar with `Path`/`Domain`/`Expires`/`Max-Age`/`Secure`/`HttpOnly`/`SameSite` (default `Lax`, 256-cookie cap), `localStorage`/`sessionStorage` (64 KiB per-Session cap), and single-document history with `pushState`/`replaceState`/`popstate`; incognito by default, nothing written to disk unless `--state-dir` is set (saved on idle reap, never loaded automatically) |
| ⏳ Wait and observation | `wait` on selector, text, textGone, state, or networkQuiet with bounded polling and deferred page `fetch()`; timeout is retryable `timeout` carrying `pendingRequests`; `observe --since` returns delta, events (200-entry log), and 50 retained revision baselines; `read` renders Markdown or visible text without refs; `find` searches snapshot lines by query/role with context; bounded diagnostics (console 100, network 100, downloads 20) |
| 🖼️ Screenshots | `1280×800` PNG rasterized with `tiny-skia` and `ab_glyph` from cached layout; `--annotate` draws numbered badges mapped to refs in `annotations`; `<img>` bytes fetched only during screenshot (PNG, 2 MiB cap, 32 URLs); agent verbs never paint (`paints` counters stay at 0); `highlightRef` returns `highlightBox` for the watch window |
| 🪟 Watch window | `zotaka-app` on eframe/egui 0.38 with `wgpu`; Session list, rendered viewport, action timeline (role/name, URL, status, duration), last-action highlight; never persists window state; auto-starts `zotakad` when the socket is missing; Wayland and X11 backends built (X11 visually verified) |
| 🔌 MCP adapter | `zotaka-mcp` over stdio and Streamable HTTP (`--http HOST:PORT`, loopback only, `/mcp`); MCP protocol `2025-11-25` handshake (also `2025-06-18`, `2025-03-26`) and modern `2026-07-28`; five default tools (`browser_snapshot`, `browser_act`, `browser_wait`, `browser_read`, `browser_screenshot`); `structuredContent` equals the CLI `--json` protocol result; `X-Zotaka-Session` selects a Session per request; `--tools` exposes a subset; protocol errors return `isError: true` typed envelopes |
| 📦 Packaging | `packaging/build.sh` builds with `[profile.dist]` and writes a tarball, `.deb`, and AppImage under `.dist/`; desktop entry and hicolor icons share the `app_id` `zotaka-app`; no GTK, WebKit, or Electron dependencies; installs and launches from the desktop entry on clean Ubuntu 24.04 on X11; installed size is 67.29 MiB against the 30 MiB budget (published shortfall) |
| 📊 Benchmark harness | Root `bench` launcher and `benches/` fixtures (static, article, SPA, form, 5000-node DOM) with pinned `chrome-headless-shell` 159.0.8154.112, sha256 downloads, cold and warm page-cache series, PSS of the process tree via `smaps_rollup`, throughput rounds, machine spec in every result, budgets in `benches/budgets.json`, and recorded results in `benches/results/` |
| ✅ Quality gates | Rust fmt, clippy, and tests (211 tests plus an ignored soak) in `.github/workflows/rust.yml`; commit header lint in `.github/workflows/commitlint.yml`; 40 Python bench tests; `packaging/verify.sh` artifact, dependency, desktop, and size checks |

## 🧱 Tech stack

| Layer | Stack |
| --- | --- |
| Workspace | Rust 1.100.1 (edition 2024), eight crates: `zotaka-protocol`, `zotaka-core`, `zotaka-js`, `zotaka-daemon`, `zotaka-worker`, `zotaka-cli`, `zotaka-app`, `zotaka-mcp` |
| Engine | `html5ever` 0.40, `cssparser` 0.38, `selectors` 0.44, `stylo` 0.26, `taffy` 0.17, `parley` 0.14, `accesskit`, embedded DejaVu Sans |
| JavaScript | V8 15.8 (`v8` 158.1.0) with a build-time startup snapshot, single-threaded platform, watchdog, heap cap |
| Daemon | Rust, Unix socket, `reqwest` 0.12 with `rustls`, `postcard` worker frames, cgroup v2, Linux namespaces, Landlock, seccomp-bpf |
| Rendering | `tiny-skia` 0.12, `ab_glyph` 0.2, PNG decode/encode, `base64` |
| Desktop app | eframe/egui 0.38.1, `wgpu`, `wayland` and `x11` features, `tiny-skia` screenshot decode |
| MCP | `zotaka-mcp` stdio JSON-RPC and Streamable HTTP, schema 2020-12 tool inputs |
| Packaging | bash, `dpkg-deb`, AppImage `appimagetool` 1.9.1 and `type2-runtime` 20251108, hicolor icons |
| Benchmark | Python 3 `bench` harness, pinned `chrome-headless-shell` |
| Tooling | Bun, Lefthook, Commitlint, GitHub Actions |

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
./target/release/zotaka act '[{"op":"type","ref":"e9","args":{"text":"agent@example.test"}}]'
./target/release/zotaka read --extract markdown
./target/release/zotaka screenshot --annotate --out shot.png
./target/release/zotaka daemon stop
```

`zotaka` auto-starts `zotakad` next to it when the socket is missing (`ZOTAKA_DAEMON_BIN` overrides the binary; `--socket` or `ZOTAKA_SOCKET` overrides the default `$XDG_RUNTIME_DIR/zotaka/zotakad.sock`). Each Session is a fresh incognito context, and `--session ID` picks one explicitly; otherwise the last opened Session is used. Add `--json` to any command for the typed protocol result.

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
| `--disk-max-bytes N` | Per-Session fetched-and-stored bytes quota | `67108864` (64 MiB) |
| `--warm-spares N` | Pre-spawned Workers | `1` |
| `--pids-max N` | cgroup `pids.max` (Worker has three threads) | `4` |
| `--script-timeout-ms N` | Script, module, timer, and lifecycle watchdog deadline | `1000` |
| `--js-heap-max-bytes N` | V8 heap cap | `67108864` (64 MiB) |
| `--settle-quiet-ms N` | Settle quiet window after actions | `25` |
| `--settle-timeout-ms N` | Settle bound | `5000` |
| `--wait-timeout-ms N` | Default `wait` bound | `5000` |
| `--wait-poll-ms N` | `wait` poll interval | `25` |
| `--state-dir PATH` | Save idle Session state as `<session>.json`; unset keeps sessions incognito and writes nothing | unset |

Environment variables:

| Variable | Purpose | Default |
| --- | --- | --- |
| `ZOTAKA_SOCKET` | Default daemon socket for CLI, app, and MCP | `$XDG_RUNTIME_DIR/zotaka/zotakad.sock` |
| `ZOTAKA_DAEMON_BIN` | Daemon binary the CLI and app auto-start | `zotakad` beside the caller |
| `ZOTAKA_WORKER_BIN` | Worker binary the daemon spawns | `zotaka-worker` beside `zotakad` |
| `ZOTAKA_MCP_TOOLS` | Default MCP tool subset | all five tools |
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
- Remaining ❌/🟡 rows in [docs/FEATURES.md](docs/FEATURES.md) are not built yet: shadow DOM and `MutationObserver`, snapshot compaction CLI flags, login SSR/MPA fixture and form POST, `zotaka watch` CLI, CDP endpoint, WPT/differential/fuzzing.

## 📚 Documentation

| Document | Contents |
| --- | --- |
| [docs/FEATURES.md](docs/FEATURES.md) | Feature-by-feature acceptance checklist and current status |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | System architecture, protocol contract, operations, security, performance budgets, and domain language |
| [docs/research/](docs/research) | Dated research reports with sources |
| [AGENTS.md](AGENTS.md) | Agent working rules, commands, and documentation routing |
