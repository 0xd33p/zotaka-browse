# Architecture Overview

Zotaka Browse is a Linux-only browser for AI agents with its own Rust engine, a per-session worker daemon, a five-verb agent protocol, and a native desktop window (`zotaka-app`) where a human watches what agents click and type. This document is a living map that gives agents and contributors a quick, comprehensive understanding of the codebase; update it as the system evolves.

> **Scope:** System architecture, protocol contract, operations, security, performance budgets, domain language, and durable decisions; maintenance rules live in [AGENTS.md](../AGENTS.md#documentation-maintenance). Dated research reports with sources live in [docs/research/](research/).

## Contents

| Section | What it covers |
| --- | --- |
| [1. Project Structure](#1-project-structure) | Repository layout and planned crates |
| [2. High-Level System Diagram](#2-high-level-system-diagram) | Components and data flow |
| [3. Core Components](#3-core-components) | Daemon, worker, agent protocol, CLI, MCP, desktop app |
| [4. Data Stores](#4-data-stores) | Session state and caches |
| [5. External Integrations](#5-external-integrations--apis) | Web platform, Chrome compatibility fallback |
| [6. Deployment & Infrastructure](#6-deployment--infrastructure) | Build, packaging, Linux integration |
| [7. Security Considerations](#7-security-considerations) | Sandboxing, isolation, trust boundary, quotas |
| [8. Development & Testing](#8-development--testing) | Checks, benchmarks, quality gates, adding a feature |
| [9. Roadmap & Budgets](#9-roadmap--budgets) | Phases, performance targets, compatibility blockers |
| [10. Project Identification](#10-project-identification) | Project metadata |
| [11. Glossary / Acronyms](#11-glossary--acronyms) | Canonical terms and acronyms |
| [12. Architectural Decisions](#12-architectural-decisions) | Durable trade-offs |

## 1. Project Structure

This is the workspace layout. Numbers in parentheses name the milestone that creates each piece ([Roadmap](#9-roadmap--budgets)).

```text
.
├── crates/                       # Rust workspace (M1)
│   ├── zotaka-protocol/          # Five-verb protocol, message types, typed errors
│   ├── zotaka-core/              # HTML load, DOM, CSS cascade, layout, snapshot
│   ├── zotaka-js/                # V8 isolate host, startup snapshot, watchers
│   ├── zotaka-daemon/            # zotakad: sessions, workers, network broker
│   ├── zotaka-worker/            # zotaka-worker: sandboxed per-Session engine process
│   ├── zotaka-cli/               # zotaka: agent CLI
│   └── zotaka-app/               # zotaka-app: egui/eframe desktop window
├── bench, benches/               # Benchmark launcher, fixtures, harness, budgets, results (M1)
├── docs/
│   ├── ARCHITECTURE.md           # This document
│   ├── FEATURES.md               # Acceptance checklist
│   ├── agents/                   # Workflow instructions for agents
│   └── research/                 # Dated research reports with sources
├── .github/workflows/            # Commitlint and Rust CI (bench never runs in shared CI)
├── AGENTS.md
├── commitlint.config.ts, lefthook.yml, package.json, bun.lock
└── rust-toolchain.toml, rustfmt.toml
```

## 2. High-Level System Diagram

```text
  agent (LLM)                                human
      │                                         │
   zotaka CLI / MCP adapter                 zotaka-app (egui window)
      │  JSON five-verb protocol                │  same protocol + frame stream
      └───────────────┬─────────────────────────┘
                      ▼
        zotakad — daemon, outside sandbox
        • owns sessions, quotas, warm worker pool
        • network broker: cookies, TLS/HTTP2, HTTP cache
        • spawns and supervises workers
                      │  postcard control messages + shared memory frames
          ┌───────────┴───────────┐
          ▼                       ▼
   worker (sandboxed)       worker (sandboxed)
   = 1 session              = 1 session
   • 3 threads (IPC, isolate, watchdog), one V8 isolate per Page, DOM arena
   • Stylo cascade + Taffy/Parley layout
   • no paint unless a human is watching
```

## 3. Core Components

### 3.1 Daemon (`zotakad`)

- **Session ownership**: one worker process per session (not per tab), three OS threads inside it (IPC/main, V8 isolate thread, watchdog thread), and one V8 isolate per Page created from the embedded startup snapshot. A warm spare worker pool (default 1) is pre-spawned before the socket opens; claiming a spare is reported as a warm start and spawning into an empty pool as a cold start, with counts and last durations in `daemon.status`.
- **Network broker**: every worker reaches the network only through the daemon, which holds the per-session cookie jar and storage, enforces quotas, and keeps one shared HTTP cache. No worker talks to the network directly. The cookie jar stores `Set-Cookie` name/value pairs and sends them as a `Cookie` header; domain, path, expiry, and SameSite rules are not enforced yet.
- **Supervision**: worker death (crash, `kill -9`, or cgroup OOM exit 137) returns a typed retryable `worker_crashed` error with session context while the daemon stays up; the session keeps its daemon-side state, and the next request respawns a worker. JS heap-cap exhaustion is not a worker crash: the worker recovers its isolate and reports a typed `heap_limit` page error while staying alive. All spawning happens in the daemon because sandboxes cannot fork.
- **Sandbox spawn**: the daemon creates a worker with `clone(CLONE_NEWUSER|CLONE_NEWPID|CLONE_NEWNET)` so the worker is PID 1 of its own PID namespace and a direct child of the daemon, writes uid/gid maps, moves the worker into a cgroup v2 leaf (`zotaka-<daemonpid>-<n>` with `memory.max`, `pids.max`, `memory.swap.max=0`), releases a spawn gate, and waits for the sandbox handshake. A runtime probe at daemon start checks user namespaces, Landlock ABI, seccomp, and cgroup delegation; where namespaces are unavailable the worker still runs with Landlock, seccomp, and cgroup, and the posture records the degradation. Stale cgroup leaves of dead daemons are removed at startup.
- **Transport**: JSON five-verb protocol to clients over a Unix socket in `$XDG_RUNTIME_DIR/zotaka` (stdio for one-shot CLI is allowed); length-prefixed `postcard` frames over an inherited `AF_UNIX` socketpair on fd 3 between daemon and worker, with one in-flight request per worker and a 128 MiB frame limit. Document bodies are sent inline today; `memfd`/`zerocopy` payload sharing is deferred until page bodies routinely exceed 1 MiB. Malformed or truncated worker frames return a typed error and never panic the daemon.
- **Subresource broker**: during `navigate` and `snapshot`, the worker asks the daemon mid-request for classic external scripts, ES modules, and `fetch`/`XMLHttpRequest` calls by sending `fetch {request_id, url, headers}` frames (worker protocol v3) and reading `fetch_result` frames; the daemon resolves the GET request through its network broker (session cookie jar, sanitized request headers forwarded, `Set-Cookie` applied to session state and filtered from response headers, status, status text, response headers, and body counted against the session disk quota), so workers still never reach the network. Non-2xx responses return their status and body to the worker; navigation still treats non-2xx as a fetch failure. Bounds: at most 16 classic external scripts, 32 module load attempts (root included, failed URLs cached), and 32 `fetch`/XHR requests per navigation, 2 MiB per classic or module script body; bodies are returned to the worker, not retained in the daemon after the response.
- **Object model**: `App → Browser(isolate) → Session(cookies/storage) → Page → Frame`, the same shape Lightpanda uses.

### 3.2 Worker (engine)

- **Process**: one binary `zotaka-worker` with three OS threads: the main IPC thread, an isolate thread that hosts the Page V8 isolates, and a watchdog thread that enforces per-script deadlines. V8 is initialized on the main thread with its single-threaded platform (no V8 worker threads), and the isolate and watchdog threads are spawned before any sandbox restriction because the seccomp denylist blocks `clone`. Each thread then sets `no_new_privs`, applies a Landlock ruleset with an empty filesystem allowlist, and installs the seccomp-bpf denylist (`execve`, `fork`, `vfork`, `clone`, `clone3`, `ptrace`, socket/connect/sendmsg syscalls, mount, unshare, setns, keyctl, bpf, io_uring, userfaultfd, `memfd_create`, capability changes, and non-native syscall arch; denied calls return `EPERM`). If Landlock is available but a thread's restriction fails, or seccomp installation fails, the worker exits during startup instead of running partially confined. The main thread probes an actual file open, fork, socket, and execve denial after the sandbox is applied and reports the result in its handshake; the worker counts its threads before applying the sandbox and reports the honest count (3). It has no network interfaces and no socket syscalls.
- **HTML**: `html5ever` parse into an own arena DOM (reset on navigation); `cssparser` parses stylesheets and declarations, `selectors` matches selectors for the cascade, and `stylo` parses and resolves CSS Color 4 values; `taffy` lays out block, flex, and grid boxes and `parley` (HarfRust) lays out text with a bundled DejaVu Sans face embedded in the binary (license in `crates/zotaka-core/assets/fonts/LICENSE`), so text metrics are deterministic and need no filesystem access inside the empty-allowlist sandbox. External link stylesheets are not fetched yet.
- **JS**: V8 15.8 through the `v8` crate 158.1.0 with a build-time startup snapshot. `zotaka-js/build.rs` concatenates `src/bootstrap/*.js` (DOM wrappers, console, timers, layout APIs, observers, media queries, `AbortController`/`AbortSignal`, `fetch`/`Headers`/`Response`, `XMLHttpRequest`, `queueMicrotask`; internal runtime hooks are non-writable), evaluates them in a default context with the single-threaded platform, and writes the blob into `OUT_DIR`; the worker embeds it with `include_bytes!` and reports its size as `js_snapshot_bytes` (505,296 bytes in this build). Each Page gets an isolate and context deserialized from that snapshot on the isolate thread (creation time is measured and reported as `page_create_ms`); the bootstrap provides `window`/`self`/`globalThis`, the minimal DOM (`document.title`, `body`, `documentElement`, `head`, `createElement`/`createTextNode`/`createComment`, `getElementById`, `querySelector`/`querySelectorAll`, `appendChild`/`removeChild`, `innerHTML`, `textContent`, attributes and `dataset`, `parentNode`/`childNodes`/`children`), `console`, and timers. Scripts run once on navigation in document order: inline classic scripts, classic external `<script src>`, inline and external `<script type=module>`, and `<script type=importmap>` (module scripts run in document order alongside classic scripts; HTML deferred-module ordering is not modeled). V8 uses an explicit microtask policy: after every script, module evaluation, timer callback, and lifecycle pass a microtask checkpoint runs and unhandled promise rejections are committed, then due timers fire in order until a budget of 256 firings or 500 ms per navigation, so microtasks run before timers and later timers stay pending. Every script, module compile/instantiate/evaluate, fetch callback continuation, timer callback, lifecycle flush, and the microtask checkpoint after any of these is armed with the watchdog (timer queue inspection too), which calls `TerminateExecution` at `--script-timeout-ms` (default 1000 ms); timeout, heap-limit termination, or repeated timer failure drops the isolate, clears module state, and recreates it from the snapshot while the DOM in `zotaka-core` stays usable on the same Page. The heap cap `--js-heap-max-bytes` (default 64 MiB) uses `ResourceConstraints` plus the near-heap-limit callback, which calls `TerminateExecution` and raises the limit instead of aborting the process; exhaustion becomes a typed `heap_limit` page error. Console messages are retained up to 100 entries per page. The `v8` prebuilt static library is downloaded from GitHub releases at build time (or built from source with `V8_FROM_SOURCE=1`).
- **Modules, fetch, and XHR**: The V8 module loader compiles each module with its resource URL, resolves static imports through a resolve callback that fetches dependencies through the daemon broker, caches modules by resolved URL per navigation (cycles share the cache), supports top-level await (the evaluation promise drains through microtask checkpoints), and serves dynamic `import()` from classic scripts and modules as a promise. Inline import maps are parsed in document order before the modules that follow them; `imports` supports exact and trailing-slash prefix mappings, `scopes` selects the longest matching referrer prefix, and bare specifiers without a mapping, unsupported schemes, and non-GET `fetch` methods reject or fail with typed errors. `import.meta.url` is the module URL (the page URL for inline modules) and `import.meta.resolve(specifier)` returns the resolved URL synchronously or throws. Module failures are typed page errors: parse/compile failures are `syntax_error`, unresolved specifiers and unsupported schemes are `unsupported`, module fetch/status/size/limit failures are `network`, and runtime throws are `exception`. `fetch(input, init)` is GET-only: it resolves relative URLs against the page URL, forwards sanitized request headers, resolves non-2xx responses with `ok=false` plus `status`/`statusText`/`url`, and exposes `Headers` (case-insensitive `get`) with `text()` and `json()` on `Response` (request bodies, non-GET methods, and `arrayBuffer()` are unsupported). The broker request runs synchronously when `fetch()` is called and the returned promise settles in a microtask, checking `signal.aborted` both before the request and at settlement, so an already-aborted signal or `abort()` immediately after starting rejects with `signal.reason`; aborting cannot cancel a broker request already in flight. `AbortController.abort(reason)` sets `aborted` and `reason` (default `DOMException` named `AbortError` with message `This operation was aborted`) once, then fires `abort` listeners and `onabort` synchronously. `XMLHttpRequest` implements minimal async GET (`open`, `setRequestHeader`, `send`, `readyState`, `status`, `statusText`, `responseText`, `response`, `responseType="json"`, `responseURL`, `getResponseHeader`, `on*` and `addEventListener` for `readystatechange`/`load`/`error`/`abort`/`loadend`, `abort()`), settling in a microtask and firing `error` for non-GET/body/transport failures. Unhandled promise rejections are tracked per promise (removed when a handler is later added) and committed at the end of each microtask checkpoint as typed `pageErrors`; errors created by module resolution, fetch, or import map paths carry hidden kind/source metadata, and stacks supply source/line/column when present. Budgets: 32 module load attempts per navigation (root included, 2 MiB each, failed URLs cached so repeated imports do not refetch), 32 `fetch`/XHR requests per navigation, and 16 classic external scripts; module fetch time counts toward the script deadline.
- **Layout APIs**: `Page` caches computed styles and layout (`css::compute_styles` and `layout::compute_layout`) keyed by the DOM revision; every DOM mutation bumps the revision, so the next geometry read or snapshot recomputes once and repeated `getBoundingClientRect`, `getComputedStyle`, and observer reads reuse the cache. Layout boxes use page coordinates with the root at (0, 0), matching Snapshot `[box=x,y WxH]`; the viewport is fixed at 1280×800 with no scrolling API yet, and script geometry is rounded to 2 decimals so `getBoundingClientRect` matches Snapshot boxes. `getBoundingClientRect` returns `{x, y, width, height, top, right, bottom, left}` and `getClientRects` returns that rect in a one-item list (empty for a zero-size box); `offsetWidth`/`offsetHeight`/`offsetLeft`/`offsetTop` and `clientWidth`/`clientHeight` are integer-rounded layout box values (`document.documentElement.clientWidth`/`clientHeight` and `window.innerWidth`/`innerHeight` report the 1280×800 viewport). `getComputedStyle(el)` returns a `CSSStyleDeclaration` supporting camelCase properties, kebab-case keys, and `getPropertyValue` for `display`, `position`, `color`, `background-color`, `font-size`, `font-weight`, `font-family`, `line-height`, `box-sizing`, and used `width`/`height` (`auto` when unlaid out); colors serialize as `rgb(r, g, b)`/`rgba(...)` while Snapshot prints the same cascade color as hex. `element.style` is a proxy over the inline `style` attribute for simple `property: value` declarations the cascade parses (for example `el.style.width = "220px"`; quoted values containing semicolons are not split), and mutations invalidate the layout cache.
- **Observers and frames**: A lifecycle flush is a bounded frame tick of at most 8 passes; each pass runs pending `requestAnimationFrame` callbacks with a millisecond timestamp since host creation, then delivers `ResizeObserver` entries, then `IntersectionObserver` entries, repeating while callbacks create new work. It runs after each script, after each timer callback, and before every snapshot. `ResizeObserver` delivers on first observation and whenever rounded width/height changes, with `contentRect` and box sizes equal to the layout box (content and border boxes are not separated). `IntersectionObserver` uses the 1280×800 viewport as root and delivers on first observation and whenever `isIntersecting` or `intersectionRatio` (rounded to 4 decimals) changes, accepting `rootMargin`/`threshold` without applying them. Both expose `observe`/`unobserve`/`disconnect`; observer and `requestAnimationFrame` state lives in the isolate, so isolate recreation on timeout or heap limit clears it. `matchMedia(query)` supports comma OR lists, `and`/`or`, `not`/`only`, `screen`/`all`/`print` types, `min-width`/`max-width`/`width`, `min-height`/`max-height`/`height`, and `orientation` against the fixed viewport; no viewport resize exists, so change listeners are stored but never fire. Each lifecycle call is watchdog-armed with `--script-timeout-ms` (up to 8 passes per flush, so a flush can take up to 8× the timeout); a callback exception is recorded as a typed `exception` page error without stopping other callbacks, and timeout or heap exhaustion follows the same isolate drop path as scripts.
- **Rendering**: agent mode paints nothing. `tiny-skia` (CPU) renders boxes, backgrounds, text, and images from layout for screenshots and the watch window; a GPU path (`vello`/`wgpu`) is a later option.
- **Accessibility**: `accesskit` node tree is the base for the agent-facing snapshot.
- **No paint means no compositor**: layout must stay real because layout APIs (`getBoundingClientRect`, `getComputedStyle`, `ResizeObserver`, `IntersectionObserver`, `rAF`) gate most real sites.

### 3.3 Agent protocol contract

The primary surface. CLI and MCP are thin clients; every verb is one JSON message and returns one JSON result.

| Verb | Input | Result |
| --- | --- | --- |
| `snapshot` | options: `interactive`, `visible`, `compact`, `depth`, `scope`, `json` | Compact text tree of the accessibility tree with `ref`s, a `generation` per document, URL, title, typed `pageErrors`, and optional `console` messages |
| `act` | ordered batch of `{op, ref, args}` (`click`, `type`, `select`, `check`, `hover`, `scroll`, `key`, `navigate`) | Post-state: delta since previous revision, URL, title, `settled`, `pendingRequests`, typed `pageErrors`; executes left to right, stops on first error with the state reached |
| `wait` | `{condition}`: selector, text, gone, network quiet, state | `{settled, pendingRequests, pageErrors}`; bounded quiet window plus in-flight request tracking, never a silent fixed sleep |
| `observe` | `{since revision}` | Delta of snapshot and events since a revision: actions taken, navigations, console and network events |
| `read` | `{extract}`: markdown, visible text, or schema | Page content for reading, no refs |

- **Refs** name a live DOM node, carry the document generation, are never recycled, and fail with a typed error (`stale_ref`, `covered`, `disabled`, `navigating`, `not_found`) that includes the current `generation`. Fallback by unique role+name only when unambiguous; otherwise the caller must take a fresh snapshot.
- **Errors** are a stable English `code` plus `message`, `retryable`, `session`, `generation`, and an optional `retry_after` in seconds (the Unix-socket equivalent of HTTP `Retry-After`, present on `quota_exceeded` and on OOM `worker_crashed`); the protocol never panics on malformed input.
- **Page errors** are typed JSON objects `{kind, message, source, line, column}`: `kind` is one of `exception`, `syntax_error`, `timeout`, `heap_limit`, `network`, `unsupported`; `source` is the script or module URL (inline scripts use `<page-url>#script-<n>`; failed `fetch`/XHR errors carry the request URL; unresolved bare specifiers carry the referrer module), and `line`/`column` are 1-based when V8 reports them (absent as `null` otherwise). Module failures are classified as `syntax_error` (parse/compile/import map JSON), `unsupported` (unmapped bare specifier, unsupported scheme/method), `network` (module fetch, status, size, limit, transport), or `exception` (runtime/instantiation). Unhandled promise rejections become typed page errors at the end of a microtask checkpoint; handled rejections do not. They appear as `pageErrors` in `snapshot` results and in `act` results after navigation; `snapshot` may also carry `console` entries `{level, message}` (`log`, `info`, `warn`, `error`, `debug`).
- **Admin and diagnostic verbs** (outside the five-verb agent surface): `daemon.status` returns sandbox posture, warm-spare pool, metrics (warm/cold starts, spawns, crashes, reaped sessions), sessions, and quotas; `session.status` returns worker PID, start kind and duration, `page_create_ms` (isolate creation from the startup snapshot), generation, tabs, cookies, storage, disk bytes, cgroup path, worker handshake fields (`threads`, `js_snapshot_bytes`, `js_snapshot_loaded`, `page_create_us`, probes), and `/proc` observations (ppid, threads, seccomp mode, `NoNewPrivs`, `NSpid`, namespace inodes); `session.close` kills the worker and removes the session and its cgroup without saving; `page.open` adds a Page to the session, enforces the tab limit, and reports `page_create_ms`.
- **Snapshots default to compact**, interactive and visible; whole-page dumps are opt-in. `screenshot --annotate` overlays numbered labels mapping to refs for the vision fallback when the tree is incomplete (canvas, WebGL, closed shadow root, blocked iframe).
- **Diagnostics** are typed JSON with IDs and timings: `console`, `network` (request ID, status, timings, bodies within retention limits), `cookies`, `storage`, `download`. Request interception (mock, abort, header, offline) is configured before first navigation.

### 3.4 CLI, MCP adapter, desktop app

- **CLI (`zotaka`)**: `open`, `snapshot`, `act`, `wait`, `observe`, `read`, `find`, `screenshot`, `console`, `network`, `cookies`, `storage`, `download`, `watch`; one short shell call per step, the daemon keeps the session alive.
- **MCP adapter**: 4–6 tools (`browser_snapshot`, `browser_act`, `browser_wait`, `browser_read`, `browser_screenshot`) with `structuredContent`, per-session header over HTTP, and a tool selector so hosts can expose less.
- **CDP endpoint**: a compatibility endpoint for Playwright/Puppeteer/Chrome DevTools MCP; it is distribution, not the agent surface.
- **Desktop app (`zotaka-app`)**: egui/eframe 0.38 with the `wgpu` backend (fallback `glow` if binary size wins); thin client, no page DOM or JS inside. Viewport uses one reused `TextureHandle` updated with `set(ColorImage)`, latest-frame-wins slot of capacity one; frames arrive as RGBA (1280×800 = 4.1 MB, 640×360 = 0.9 MB). Timeline lists every action; the viewport highlights the element acted on. Takeover maps pointer/keyboard through the letterboxed image rectangle only when explicitly enabled. Stable `app_id` matches the `.desktop` basename; window position is never persisted (Wayland forbids it).

## 4. Data Stores

- **Session state**: the daemon's network broker holds each session's cookie jar and storage map (storage and full cookie semantics land with the session-state ticket); fresh incognito-style context per task, nothing shared with a host browser profile. On idle timeout the daemon writes `<state_dir>/<session>.json` (`session`, `cookies`, `storage`, `saved_at`) before reaping the session; default `state_dir` is `sessions/` next to the socket, overridable with `--state-dir`.
- **HTTP cache**: one cache owned by the daemon, keyed to remain session-safe; no browser-grade Rust crate exists yet, so the cache is ours.
- **No database**: sessions are in-memory and ephemeral; an idle timeout saves state then reaps, an explicit `session.close` reaps without saving.
- **Disk**: only recordings/screenshots the caller asks for, under XDG data directories.

## 5. External Integrations / APIs

- **Web platform**: HTTP/1.1–2 through `hyper`/`reqwest` + `rustls`; TLS cipher suites, ALPN, HTTP/2 stream counts, and header order must match Chrome or logins fail with 403 (Lesson from Ladybird). HTTP/3 only if a target site needs it.
- **JS runtime**: V8 15.8 (`v8` crate 158.1.0) is a build dependency, statically linked with a custom startup snapshot generated by `zotaka-js/build.rs`; the prebuilt archive downloads from GitHub releases at build time (cold release build about 2 minutes on the dev host). The release `zotaka-worker` is 71.71 MiB unstripped (53.67 MiB after `strip --strip-all`), which is the dominant packaging cost.
- **Compatibility fallback**: a `PageBackend` trait with the own engine as default and an opt-in `chrome-headless-shell` backend behind CDP for pages the own engine cannot render (labelled, never default). It costs ~184 MB PSS, which is why it stays opt-in.
- **Anti-bot**: Cloudflare challenges do not pass in Servo 0.9 or Ladybird today; the snapshot reports blocked/challenge pages instead of pretending success.

## 6. Deployment & Infrastructure

- **Platform**: Linux only, x64 + arm64, Wayland and X11. No Windows/macOS code paths; no GTK, WebKitGTK, or Electron runtime.
- **Artefacts**: static tarball → `.deb` and AppImage (cargo-packager) → AUR/Flatpak later. The full install (app + daemon + CLI) targets ≤ 30 MiB.
- **Desktop entry**: `.desktop` file and icon whose basename equals the app's `app_id`; launches `zotaka-app`.
- **Runtime dependencies** (Debian names): `libwayland-client0`, `libxkbcommon0`; X11: `libx11-6`, `libxkbcommon-x11-0`, `libxcursor1`, `libxrandr2`, `libxi6`; wgpu: `libvulkan1` plus Mesa ICD (llvmpipe/lavapipe when no GPU); `fonts-noto-cjk` as Recommends. No CPU-only renderer exists in eframe, so software rendering needs Mesa.
- **Flatpak later**: `--socket=wayland --socket=fallback-x11 --share=ipc --device=dri`, `--filesystem=xdg-run/zotaka` for the daemon socket, `--talk-name=org.a11y.Bus` for screen readers; a sandboxed app cannot spawn the host daemon.
- **Toolchain**: `rust-toolchain.toml` pins stable with `clippy` and `rustfmt`; edition 2024. Rust checks are defined in [AGENTS.md](../AGENTS.md#commands) and run in `.github/workflows/rust.yml`.
- **Configuration**: `zotakad` flags: `--socket PATH`, `--max-tabs N` (default 8), `--idle-timeout-ms N` (default 300000), `--memory-max-bytes N` (default 256 MiB), `--disk-max-bytes N` (default 64 MiB), `--warm-spares N` (default 1), `--pids-max N` (default 4, covering the worker's three threads), `--script-timeout-ms N` (default 1000), `--js-heap-max-bytes N` (default 64 MiB), `--state-dir PATH`; `ZOTAKA_WORKER_BIN` overrides the worker binary path.

## 7. Security Considerations

- **Trust boundary**: page content, page JS, and WebMCP-style page tools are untrusted; page JS and model-written code never read secrets. Secrets are injected at action time.
- **Sandbox**: workers run under user, PID, and network namespaces, Landlock, and seccomp-bpf, plus `no_new_privs`. The daemon probes user namespaces, Landlock ABI, seccomp, and cgroup delegation at runtime and degrades to Landlock + seccomp + cgroup where namespaces are unavailable (containers). V8 is initialized with its single-threaded platform and the isolate and watchdog threads are started before any Landlock/seccomp restriction; every thread applies `no_new_privs`, the empty-allowlist Landlock ruleset, and the seccomp denylist itself, so the V8 thread cannot open files, fork, or create sockets either. The worker is PID 1 in its PID namespace and a direct child of the daemon; its posture is visible from `/proc` (`ns/{pid,net,user}` inodes differ from the daemon, `NSpid` ends in 1, per-thread `Seccomp: 2` and `NoNewPrivs: 1`) and from `session.status`. All spawning stays in the daemon; worker seccomp denies fork/clone/execve and socket syscalls. Page scripts reach external scripts, modules, and `fetch`/XHR responses only through the daemon's subresource broker; request headers from page JS are filtered to forbid credential and transport headers, and set-cookie headers are applied to the session cookie jar without being exposed to page JS.
- **Isolation by construction**: one process per session, per-session cookie jar/storage in the daemon broker, strict tab ownership, explicit `session.close`, idle timeout save-then-reap.
- **Quotas**: per-session tab (`--max-tabs`), idle (`--idle-timeout-ms`), memory (`--memory-max-bytes` through cgroup v2 `memory.max`, with `memory.swap.max=0` and `pids.max`, default 4), and disk (sum of fetched document, script, module, and `fetch`/XHR bodies per session, `--disk-max-bytes`) limits. Exceeding tabs or disk returns typed `quota_exceeded` (retryable, `retry_after` seconds); exceeding memory OOM-kills the worker and returns typed retryable `worker_crashed` with `retry_after` and an out-of-memory message, after which the next request respawns. Page JS is additionally bounded inside the worker by `--js-heap-max-bytes` and `--script-timeout-ms` for scripts, modules, fetch continuations, timers, observers, and rAF callbacks, with per-navigation caps of 16 classic scripts, 32 module load attempts, and 32 fetch/XHR requests: heap exhaustion or a busy loop becomes a typed `heap_limit`/`timeout` page error and the worker stays alive. cgroup leaves are removed on close, crash, and reap; stale leaves of dead daemons are cleaned at startup. Over HTTP the fleet layer answers 429 with `Retry-After`; over the Unix socket the same signal is the error's `retry_after` field.
- **CSP/CORS**: the engine enforces the same policy family as mainstream browsers (decided at the engine, not the site); COOP/COEP support is partial and called out.
- **IPC hardening**: typed decoders with explicit error enums and length-prefixed `postcard` frames bounded at 128 MiB; malformed or truncated frames, failed handshakes, and unspawnable worker binaries return typed errors and cannot panic the daemon.
- **Secrets**: session storage may hold credentials only when the caller asks for persistence; default sessions are incognito.

## 8. Development & Testing

### Checks

Root: `bun install`, `bunx lefthook install`; commit messages are linted by `lefthook` locally and `.github/workflows/commitlint.yml` in CI. Rust checks are defined in [AGENTS.md](../AGENTS.md#commands) and run in `.github/workflows/rust.yml`.

### Benchmarking

`bench` (root launcher) and `benches/` hold fixture pages (static, article, SPA, form, 5000-node DOM), a local server, the pinned `chrome-headless-shell` download with sha256 verification, budget rows (`benches/budgets.json`), and recorded raw results (`benches/results/`). Zotaka samples carry `page_creation_ms` read from `session.status` when the worker reports it (isolate creation from the startup snapshot) and `null` otherwise. The zotaka engine declares `js`, `fetch`, and `css_layout` capabilities; the SPA fixture exercises ES modules, top-level await, and `fetch`. `./bench --download` verifies the pin; `./bench --json` runs the suite and writes raw per-run samples plus a machine spec in every file. Memory is PSS of the process tree via `smaps_rollup`, sampled at a 5 ms target interval with observed gaps recorded (cgroup `memory.peak` is not used because systemd moves Chrome out of a harness cgroup on this host); cold page cache uses `posix_fadvise(DONTNEED)` when `drop_caches` is not writable, warm uses file preload, reported as separate series. Loopback fixture server; injected-RTT runs remain future work. Never benchmark in shared CI. Claims are conditional sentences that name the machine, the fixture, and the sample size, and the losing axis is published.

### Conformance and correctness

- WPT pass count tracked per commit, with the trend and failure classes published.
- Differential harness: same URL → compare DOM text, accessibility tree, and layout boxes against a pinned Chromium.
- `cargo-fuzz` on every byte-parsing surface (CSS, protocol, image decoders); `proptest` on serialisation round-trips; `rr` for intermittent failures.
- Soak: 1000 sessions with no leaked workers or memory growth; worker death yields a typed retryable error and a single client retry succeeds after respawn. The manual soak lives in `crates/zotaka-daemon/tests/soak/main.rs` (`#[ignore]`): `cargo test -p zotaka-daemon --test soak -- --ignored --nocapture`; it reports worker count, leftover cgroup leaves, tree PSS samples, and per-session worker PSS percentiles.
- Acceptance criteria for every feature live in [FEATURES.md](FEATURES.md).

### Adding a feature

1. Name the concept in the glossary if it is new, using the domain vocabulary.
2. Add the acceptance rows to [FEATURES.md](FEATURES.md) first.
3. Implement the thinnest vertical path (protocol → daemon → worker → CLI/app) with the tests that can fail.
4. Add the bench fixture if performance can regress.
5. Tick the rows only after trying it against the code.

## 9. Roadmap & Budgets

### Phases

| Phase | Window | Scope |
| --- | --- | --- |
| **M1** | weeks 0–8 | Workspace, protocol, bench harness; static + styled page; V8 + layout APIs; ES modules, fetch, session state; actions with refs/settle; wait/observe/read; screenshot rasterizer; `zotaka-app` window with viewport, timeline, highlight; worker-per-session, warm spare, sandbox; MCP adapter; `.deb` + AppImage |
| **M2** | months 3–18 | Live frame stream and takeover; paint path (tiny-skia → Vello/wgpu); CSS breadth, shadow DOM, iframes, workers, Canvas 2D, CSP/CORS, WebCrypto, HTTP cache, Chrome-parity TLS/HTTP2; CDP endpoint; crash containment process-per-site; WPT runner and differential harness in CI; Chrome compatibility backend |
| **M3** | years 1–3 | Broad popular-site fidelity: full SPA routing, complex CSS, WebGL, WebAssembly, virtualised lists, editors; public task-success runs at 1/25/100 sessions |

Not in scope: Windows, macOS, service workers (omitted deliberately, sites that require them report a typed error), pixel-accurate rendering in agent mode.

### Performance budgets

| Metric | Target | Reference point |
| --- | --- | --- |
| Cold start, static page (spawn → snapshot) | p50 ≤ 20 ms, p95 ≤ 50 ms | chrome-headless-shell 77–274 ms |
| Cold start, JS page | p50 ≤ 100 ms | — |
| Warm click → DOM visible | p50 ≤ 10 ms | none published |
| PSS per idle session | p50 ≤ 20 MB, p95 ≤ 30 MB | Lightpanda 21–27 MB, Chrome 184 MB |
| Sessions per GB | ≥ 32 | Lightpanda ~36, Chrome ~5 |
| Binary | ≤ 30 MiB | Lightpanda 62 MiB, Chrome 150 MiB |
| Static throughput, 8 vCPU, 25 workers | ≥ 200 pages/s | Lightpanda 194 pages/s |

A 20 ms cold start is only reachable with no JS engine init on the static path and a pre-forked worker pool; warm-worker latency is published separately.

Measured on the dev host (Intel i5-10400F, 12 logical CPUs, Linux Mint 22.3, x86_64) with `./bench --json --runs 1 --fixtures static --no-write` and `./bench --json --runs 1 --fixtures spa --no-write` on 2026-12-30; these are one-run mini runs, not a pinned reference baseline. Zotaka static: cold start 66.4 ms (cold page cache) / 24.7 ms (warm cache), snapshot 0.6 / 0.4 ms, `page_creation_ms` 18.9 / 5.5 ms, peak PSS 22.5 / 22.3 MiB, throughput 76.2 / 77.2 pages/s. Chrome headless shell static: 345.5 / 193.2 ms cold start, peak PSS 145.7 / 158.7 MiB. Zotaka SPA status ok: cold start 161.7 / 106.5 ms, snapshot 0.4 / 0.3 ms, `page_creation_ms` 17.5 / 5.2 ms, peak PSS 26.1 / 27.2 MiB, snapshot 3,563 bytes, throughput 26.2 / 26.2 pages/s; chrome-headless-shell SPA: 730.5 / 238.5 ms cold start, peak PSS 152.3 / 165.3 MiB. Startup snapshot: 505,296 bytes in this build, generated in about 35–62 ms at build time. Release binaries: `zotaka-worker` 72.05 MiB (75,554,800 B; 53.94 MiB / 56,556,480 B stripped), `zotakad` 6.17 MiB (6,471,088 B), `zotaka` 0.81 MiB (852,208 B), `zotaka-app` 0.42 MiB (441,368 B); total 79.46 MiB against the 30 MiB install budget, so the binary-size budget is exceeded by the static V8 link and the shortfall is published here. Startup and memory targets are also short of budget in these mini runs (cold start p50 target 20 ms; idle PSS target p50 20 MB / p95 30 MB).

### Compatibility blockers

1. **Layout APIs** — layout cannot be skipped; only paint.
2. **`Intl`** — requires V8 or SpiderMonkey; QuickJS and Boa are excluded.
3. **History, storage, cookies SameSite, forms, shadow DOM, MutationObserver**.
4. **CSP/COOP/CORS** and **Chrome-parity TLS/HTTP2 fingerprints** — required for logins.
5. **Anti-bot challenges** — expected to fail; reported explicitly.
6. **Service workers** — omitted.

### Known risks

- An own engine is expensive: Lightpanda needed 3 years and 10k commits for ~89% WPT (paint skipped), Blitz 2.4 years for 11.1% WPT without JS, Servo 14 years for 76.7%. A 1–5 person team should expect an agent browser for SSR/login/simple SPA in 6 months, broad popular-site fidelity in 1–3 years, never Chrome-parity quickly.
- V8 packaging on Linux: the build and custom startup snapshot work (prebuilt `v8` 158.1.0 archive, 485 KB snapshot, about 2 minutes cold build), but static linking pushes `zotaka-worker` to 71.71 MiB (53.67 MiB stripped), far over the 30 MiB install budget; packaging needs size work (strip, link strategy, or a different snapshot/engine trade-off). Page creation from snapshot adds 9–25 ms and idle PSS is 25–26 MiB in the mini run, within the PSS p95 budget but above the PSS p50 target and the static cold-start target.
- The top-N site list that defines "popular" is not chosen yet; it is required before any monthly compatibility claim.
- Anti-bot behavior is legal- and site-policy-sensitive; the lab needs its own harness.

## 10. Project Identification

- **Project Name:** Zotaka Browse
- **Primary Contact/Team:** Repository maintainers
- **Date of Last Update:** 2026-12-30

## 11. Glossary / Acronyms

### Domain language

**Session**: One isolated browser identity: its cookie jar, storage, history, and one worker process; a task gets a fresh session unless it asks to persist one.
_Avoid_: context, profile, browser instance.

**Page**: One document inside a Session, with one DOM, one V8 isolate, and its own generation counter.
_Avoid_: tab, window, document (as a noun for the object).

**Frame**: A nested browsing context inside a Page.
_Avoid_: iframe (as a generic noun).

**Worker**: The sandboxed process that hosts one Session's engine (DOM, JS, layout).
_Avoid_: renderer, browser process, tab process.

**Warm spare**: A pre-spawned, sandboxed Worker with no Session yet, claimed by the next new Session; claiming one is a warm start, spawning with an empty pool is a cold start.

**Daemon** (`zotakad`): The unsandboxed supervisor that owns sessions, the network broker, spawning, and supervision.
_Avoid_: server, host process.

**Snapshot**: The compact accessibility-tree text (plus refs and generation) that the agent reads to understand the Page.
_Avoid_: DOM dump, aria snapshot, tree dump.

**Ref**: The opaque handle in a Snapshot that names a live DOM node, bound to its document Generation.
_Avoid_: element id, selector, locator.

**Generation**: The counter that changes when a Page is replaced by a navigation, invalidating earlier Refs.
_Avoid_: epoch, version, revision.

**Action**: One operation in an `act` batch (click, type, select, check, hover, scroll, key, navigate), addressed by Ref.
_Avoid_: command, step, event.

**Settle**: The bounded wait after an Action until the Page is quiet (no pending requests, no pending layout) before the result returns.
_Avoid_: wait for idle, sleep, timeout.

**Watch**: A human viewing a Session in `zotaka-app`: event timeline plus a rendered viewport, with pixels only while someone is watching.
_Avoid_: live view, screencast, stream (for the feature).

**Backend**: The engine implementation behind the Page interface: the own engine by default, an opt-in `chrome-headless-shell` compatibility backend otherwise.
_Avoid_: driver, adapter.

**Transport**: The client-facing channel of the five-verb protocol: Unix socket in `$XDG_RUNTIME_DIR/zotaka` or stdio.
_Avoid_: API, endpoint, bus.

**Subresource broker**: The daemon-side GET exchange that lets a Worker load classic scripts, ES modules, and `fetch`/XHR responses without network access of its own, applying the session cookie jar, header filtering, and disk quota.
_Avoid_: proxy, downloader.

**Module loader**: The Worker's V8 module system that compiles module scripts, resolves static and dynamic imports through import maps, caches modules per navigation, and surfaces module failures as typed page errors.
_Avoid_: bundler, resolver.

**Import map**: An inline `<script type="importmap">` JSON document mapping bare module specifiers to URLs through `imports` and `scopes`, read in document order before module resolution.

### Acronyms

| Term | Meaning |
| --- | --- |
| CDP | Chrome DevTools Protocol |
| DOM | Document Object Model |
| M1/M2/M3 | Milestones in [Roadmap](#9-roadmap--budgets) |
| PSS | Proportional Set Size (memory measure) |
| SPA | Single-Page Application |
| WPT | Web Platform Tests |

## 12. Architectural Decisions

- **Own engine in Rust**: assembled from proven crates (`html5ever`, `stylo`, `taffy`, `parley`, `accesskit`) rather than embedding Servo or Blink; the DOM and Web APIs are ours. Servo is not embedded (monthly breaking semver, no 1.0, 0/31 service-worker WPT, no security guarantees); its crates are reused. See [docs/research/01-engine-landscape.md](research/01-engine-landscape.md).
- **V8 through the `v8` crate** (rusty_v8 158.1.0, V8 15.8) with a build-time startup snapshot generated by `zotaka-js/build.rs`; the single-threaded V8 platform keeps the worker at three OS threads. QuickJS and Boa are rejected on `Intl` and speed; SpiderMonkey is the documented fallback if V8 packaging hurts.
- **Agent mode paints nothing**: layout is mandatory, paint is on demand (screenshot, Watch). This is the core of the lightness claim.
- **Process model**: one worker per Session with a warm spare, not per tab; process-per-site containment is a later strengthening. The daemon owns spawning, the network, and the cache.
- **Protocol first**: the five verbs are the contract; CLI and MCP are clients; CDP is only a compatibility endpoint. Snapshots default compact and visible; refs carry a generation and never recycle.
- **Watch is event-first**: the timeline is always free; pixels only while a human watches. `zotaka-app` is a thin egui client and holds no page DOM or JS.
- **Linux only** (x64 + arm64, Wayland + X11); no GTK/WebKit/Electron runtime; `.deb` + AppImage packaging.
- **PageBackend trait**: the own engine is the default backend; `chrome-headless-shell` is an opt-in labelled fallback so reliability does not wait on CSS coverage.
- **Licence**: MIT; permissive local-first core (competitors are AGPL/SSPL).
- **Metrics day one**: `bench`/`benches/` exist before claims; PSS over RSS, warm pool, both cold and warm cache, raw JSON published.
