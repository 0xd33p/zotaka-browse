# 03 — Architecture & Reliability for a Low-Resource Agent Browser

Researched 2026-12-30. Sources are primary (engine docs, kernel/Apple/Microsoft docs, crate docs, project posts) unless a row is marked *secondary*. Claims are dated; anything unverified is listed under "Unknowns".

## 0. Summary of what the evidence supports

| Goal | Mechanism with published evidence | Avoid |
|---|---|---|
| Low memory | No paint/compositing path + arena-per-page + V8 snapshot (Lightpanda: 123 MB PSS for 25 parallel processes vs Chrome 2.0 GB) | One V8 isolate + one DOM heap per tab inside one process |
| Low latency | Warm spare renderer process (Ladybird), startup snapshot (V8: 40 ms → <2 ms per context), mold linker, PGO/LTO | Spawning and cold-initialising per request |
| Few defects | Process boundary per untrusted site, WPT as a tracked number, differential runs vs Chromium, fuzzing the parsers | Sharing an address space between sessions |
| Isolation for agents | Per-session cookie jar/storage, fresh incognito-style context per task, sandboxed workers | Reusing the user's browser profile or cookies |

## 1. Process architecture

### 1.1 What each engine chose and why

| Engine | Model | Stated reason / cost | Source (date) |
|---|---|---|---|
| Chromium | Process per *site instance*; browser, renderer(s), GPU, network service, utility processes | Stability (crash containment), security (site isolation after Spectre), parallel responsiveness "at the cost of some memory overhead for each process" | chromium.googlesource.com `docs/process_model_and_site_isolation.md` (accessed 2026-12-30) |
| Chromium (measured cost) | +50% renderer count | Site Isolation costs **9–13% total memory** and **<2.25% page-load latency** | Reis, Moshchuk, Oskov, USENIX Security 2019 |
| Chromium (low-memory mode) | Partial isolation on Android; full isolation requires ≥2 GB RAM device | Memory is the binding constraint on small devices | Chromium process model doc (accessed 2026-12-30) |
| Firefox | Process-per-site (Project Fission, 2021); parent process brokers all children; `dom.ipc.processCount` default **8** (4 under ASan/TSan) | Spectre mitigation; web content in parent is a crash | hacks.mozilla.org 2021-05; Firefox source docs; searchfox `modules/libpref/init/all.js` (2026) |
| WebKit | WebKit2: UI, network/storage, GPU, multiple sandboxed web-content processes; site isolation for cross-origin iframes is later work | Same stability/security split; storage partitioned per origin | WebKit Contributor Meeting 2022 notes |
| Ladybird | UI, **Hub** (broker, owns cookies/storage, launches everything), Compositor, **WebContent per site group with one spare kept warm**, RequestServer per site, ImageDecoder per site, per-renderer media helpers | "A helper that crashes takes down as little as possible"; sandboxes prevent spawning, so only Hub spawns | Ladybird `Documentation/ProcessArchitecture.md` (2026) |
| Servo | Single Constellation in embedder; with multiprocess on, **each script thread runs in its own content process**; multiple script threads per process allowed | Isolation without per-tab fixed cost | book.servo.org architecture (accessed 2026-12-30) |
| Lightpanda | **One OS process**; one V8 isolate per Browser (isolates are thread-affine, so one browser = one thread); Page/Frame per session; per-page Zig arena returned to a process-wide pool on navigation | Drops paint/compositing entirely; "flat and predictable" per-page cost | lightpanda.io/docs/core-concepts/architecture-overview (accessed 2026-12-30) |

### 1.2 Published numbers to plan with

| Number | Value | Source (date) |
|---|---|---|
| V8's share of renderer process memory | up to 60%, average 40% | v8.dev/blog/pointer-compression (2020-03-30) |
| Tagged values share of V8 heap | ~70% (motivation for pointer compression) | same |
| Site Isolation total memory overhead | 9–13% | USENIX Sec 2019 |
| Dynamic-loader relocations amortised by a Linux zygote | ~6 MB and ~60 ms per child | chromium `docs/linux/zygote.md` (accessed 2026-12-30) |
| Lightpanda vs headless Chrome, 25 parallel pages (AWS m5.xlarge) | 123 MB / 4.81 s vs 2.0 GB / 46.70 s (PSS via `smem`) | lightpanda.io/docs/core-concepts/benchmarks (accessed 2026-12-30) |
| Lightpanda, 1000 parallel processes | 410 MB, 5.23 s (Chrome 4.2 GB) | same |
| Lightpanda vs Chrome, single page over CDP | 16 ms / 21.2 MB vs 185 ms / 402.1 MB, 100 runs | same |
| Renderer RSS baseline | not published by Chromium; 80–300 MB figures seen are *secondary blogs* — do not cite | — |

Reading of the numbers: the dominant per-session cost is a **V8 isolate + DOM heap + process scaffolding**, and Chrome's throughput plateaus past ~5 tabs because tabs share a process and contend (Lightpanda benchmark, 2026). For 100 agent sessions on one box, the only architecture that fits a few hundred MB is Lightpanda's: one thread-affine JS context per session, explicit arenas, no pixels, and a *process per N sessions* (not per tab). Process-per-session only pays off when crash containment or untrusted-code sandboxing per session is required — which for an agent visiting arbitrary pages it is. Recommendation: **process per session (or per small group), with a warm spare, not process per tab**, and a supervisor outside the sandbox.

### 1.3 Tab/session lifecycle controls worth copying

- **Freezing** suspends timers, event handlers, promise resolvers without unloading; **discarding** unloads. Chrome 133 (Feb 2025) freezes CPU-intensive hidden background tabs after 5 minutes and dispatches `freeze`/`resume` events. Source: developer.chrome.com/blog/freezing-on-energy-saver (2025-01).
- **Memory Saver** deactivates unused tabs and reloads on access, with moderate/balanced/maximum levels. Source: support.google.com/chrome/answer/12929150 (accessed 2026-12-30).
- For an agent browser the equivalent control is cheaper still: drop an idle session's heap outright (reload on next command) — Lightpanda resets per-page arenas on navigation, so discarding costs a re-fetch, not a JIT warm-up. No published browser applies freeze/discard to agent sessions yet.
- **Spare process**: Ladybird keeps a WebContent process "ready for the next tab"; Chromium's paper describes parallelising process creation with network requests and "carefully managing a spare process" (USENIX Sec 2019). This is the cheapest latency win available for per-session process models.

## 2. IPC & concurrency in Rust

| Need | What the reference engines use | Rust choice for zotaka-browse |
|---|---|---|
| Small control messages | Ladybird `LibIPC` over **Unix domain sockets**, custom wire format, fds as attachments beside the bytes; Rust `wire.rs` landed 2026 (`Encode`/`Decode` derive, explicit `SizeTooLarge`/`InvalidUtf8` errors) | Length-prefixed `postcard` 1.2 over `interprocess` 2.4 (Unix sockets, Windows named pipes, macOS) |
| Bulk data (DOM snapshots, rendered bitmaps, network bodies) | Firefox IPDL `Shmem`/`SharedMemory`, "used aggressively" by WebRender and GPU process (Firefox source docs); Ladybird ImageDecoder decodes **into shared memory** and hands it to clients | `memfd_create`/shm + fd passing, `zerocopy` 0.8 views; no copy through JSON |
| Channel abstraction | Servo `ipc-channel` (serde; fd passing on Unix, Mach ports on macOS, named pipes on Windows; always unbounded, `send()` never blocks) | Use only if channels-inside-channels are wanted; otherwise plain typed messages |
| RPC | none of Servo/Ladybird/Lightpanda use an RPC framework | `tarpc` 0.38 is fine for a *control plane* (session admin), not the hot DOM path |
| Async runtime | Ladybird and Firefox do not use tokio in renderers; they use a cooperative event loop per process | `tokio` in the **supervisor/network** side only; keep workers single-threaded, one `LocalSet`/thread per session (Lightpanda: isolate has thread affinity) |

Design rules that follow: (a) **one direction per pipe**, supervisor never blocks on UI/worker (Ladybird: "Hub never waits for UI, which is why they cannot deadlock"); (b) put serialization at the edge — Servo's `ipc-channel` documents that channels are unbounded and `send()` never blocks, which is a memory-growth hazard under a slow consumer; bound queues at the protocol level; (c) explicit, typed decode errors (Ladybird's `DecodeError` enum) rather than panics, because IPC input is attacker-controlled.

## 3. Startup and performance techniques

| Technique | Published effect | Source (date) |
|---|---|---|
| V8 startup snapshot | context creation **40 ms → <2 ms** desktop; 270 ms → 10 ms mobile; cannot capture API callbacks or external typed-array stores | v8.dev/blog/custom-startup-snapshots (2015-09-25) |
| Snapshot embedded in binary | Lightpanda loads a V8 snapshot blob at build time: "removes most of the isolate warm-up cost" | Lightpanda architecture doc (accessed 2026-12-30) |
| Spare warm process | one WebContent kept ready; Chromium parallelises spawn with network | Ladybird ProcessArchitecture.md; USENIX Sec 2019 |
| Zygote/prefork | amortises ~6 MB + ~60 ms of loader work per child | chromium `docs/linux/zygote.md` |
| PGO + LTO in release | standard for Firefox and Chrome; LTO enables cross-CGU inlining | Firefox build docs; BOLT paper (Meta 2018) |
| BOLT post-link layout | 2–15% CPU reduction on large binaries (Meta); Firefox enabled BOLT for clang-21 builds (bug 2005140, late 2025); Linux-only | engineering.fb.com 2018-06-19; bugzilla.mozilla.org 1789087, 2005140 |
| mold linker | Aug 2026 bench: **4.9× faster than lld** at median (Firefox 149: 5.11 s → 0.78 s) | github.com/rui314/mold README (2026) |
| Allocator | No general winner. Jul 2025 Rust-app measurements showed tcmalloc best on RSS/time; mimalloc 2.2.4 regressed vs 2.1.7. *Secondary* (HN comment, 2025) | news.ycombinator.com/item?id=47403847 |
| io_uring, HTTP/3 | No primary measurement of benefit for a browser; keep hyper for HTTP/1–2, add quinn only if a target site needs h3 | — |

Lazy init rule: pay for V8 isolate creation and snapshot deserialisation **once per worker process at spawn**, in the spare, before the first request; everything else (parsers, JS API objects, storage handles) per document.

## 4. Measuring honestly

| Metric | Correct instrument | Pitfall |
|---|---|---|
| Memory, whole machine | `smem` or sum of `/proc/*/smaps_rollup` `Pss` | RSS double-counts shared pages (V8 code, libc, snapshots, shared memory) across process-per-site models |
| PSS | `/proc/pid/smaps_rollup` (kernel ABI documented 2017): one `[rollup]` line, Pss/Pss_Anon/Pss_File/Pss_Shmem pre-summed | PSS is a share-weighted estimate; changes with how many processes run |
| USS (true private cost) | `Private_Clean + Private_Dirty` from the same file | understates the cost of a lone process that keeps shared pages alive |
| Peak vs steady | sample every 100 ms and report **peak** and post-GC steady state | Lightpanda reports peak PSS sampled at 100 ms; a single end-of-run sample hides spikes |
| Cold start | wall-clock from exec to "CDP/session ready" | including the V8 snapshot load but excluding client connect time |
| TTFB, page-ready | per navigation, p50/p95 | network variance; pin to a local server as Lightpanda did |
| Time-to-first-actionable-snapshot | define locally: navigation start → stable DOM + accessibility tree emitted on the protocol | no standard definition exists; must be specified in-repo before it can be compared |

Also report address-space reservation separately: with pointer compression V8 places an isolate's heap in a 4 GB-aligned region (v8.dev 2020-03-30), so a `VSZ` number will look alarming and mean nothing.

## 5. Reliability engineering for "fewest bugs"

| Practice | Evidence it works | Source (date) |
|---|---|---|
| WPT as a tracked, published number | Servo 2025: score 48.2% → 61.6%, subtests 69.9% → 93.4% (1,866,247 / 1,998,146); Servo cautions totals differ from wpt.fyi and that Oct 2025 gained 188,281 subtests with **no code change** as tests were added | blogs.igalia.com/mrego/servo-2025-stats (2026-01); servo.org/wpt |
| WPT milestone tracking | Ladybird passed 90% of WPT subtests in Oct 2025 (1,964,649) | ladybird.org/newsletter/2025-10-31 |
| Shared interop suite | Interop 2026: 20 focus areas + 4 investigations; **accessibility-tree consistency across browsers** is an open investigation | web.dev/blog/interop-2026; hacks.mozilla.org 2026-02 |
| Differential testing vs Chromium | WPT is the static half; a live differential harness (same URL → compare DOM text, computed a11y roles, layout boxes against a pinned Chromium build) is the dynamic half. No published agent-browser does this at scale — *unknown* | — |
| Fuzzing | `cargo-fuzz` (libFuzzer) and `afl.rs`, coverage-guided, structure-aware targets recommended for parsers | rust-fuzz.github.io/book |
| Property-based tests | `proptest` with automatic shrinking; use on parser round-trips (DOM → serialise → parse) and URL/header handling | proptest-rs.github.io |
| Deterministic replay | `rr` records once, replays deterministically; Firefox integrates it into test harnesses and documents `--chaos` mode to expose races | rr-project.org; firefox-source-docs debugging with rr |
| JS-hang watchdog | Firefox ships `dom.use_watchdog` (true by default) to stop runaway scripts | searchfox `modules/libpref/init/all.js` (2026) |
| Structured cancellation | per-session supervisor with a deadline on every navigation and script evaluation; kill the worker on overrun, not the daemon | design rule; no published metric |
| Soak/chaos | Chrome's freeze/discard (2025) is the production version; no published agent-browser soak numbers exist | developer.chrome.com 2025-01 |

Defect-rate levers ranked by evidence: (1) sandboxed process boundary per untrusted site so a renderer bug is a lost session not a lost daemon; (2) WPT number in CI plus daily dashboard diff; (3) fuzz every byte-parsing surface (HTML via html5ever is already fuzzed upstream; CSS, image decoders, protocol decoders are ours); (4) rr for anything intermittent; (5) explicit error enum over the IPC boundary so malformed input cannot panic the supervisor.

## 6. Sandboxing and hardening

| Platform | Mechanism | Notes / pitfalls | Source (date) |
|---|---|---|---|
| Linux | `setuid` helper, **namespaces** (PID/net), **seccomp-bpf** allow-list; SELinux/AppArmor no longer used | Layers are combined "to achieve both confinement … and reduction of the exposed kernel attack surface"; setuid helper creates empty namespaces at launch | chromium `sandbox/linux/README.md` (accessed 2026-12-30) |
| Linux, unprivileged | **Landlock** stackable LSM; filesystem rules since ABI v1, TCP port rules since ABI v4, UDP since v10; call returns `ENOSYS` if unsupported | Works without root, no namespaces needed; must probe ABI at runtime and degrade | docs.kernel.org/userspace-api/landlock.html (accessed 2026-12-30) |
| Linux, helper | `bubblewrap` (containers/bubblewrap) is the common unprivileged wrapper for user namespaces | — | — |
| macOS | Seatbelt profiles | **The kernel does not kill a process when its parent dies** — Ladybird ships a `ProcessReaper` helper for exactly this | Ladybird ProcessArchitecture.md (2026) |
| Windows | AppContainer / Less-Privileged AppContainer (LPAC) low-box token with no capabilities ⇒ **no network**; user-mode, no admin, Windows 10+ | Chromium "Windows sandbox is a user-mode only sandbox" | chromium `docs/design/sandbox.md` (accessed 2026-12-30) |

Pitfalls observed in the sources: sandboxes prevent forking, so **all spawning must go through the one unsandboxed broker** (Ladybird Hub); a site's renderers may *share* a RequestServer/ImageDecoder, and that shared decoder sees every image it serves — Ladybird scopes it per site and separates private browsing (ProcessArchitecture.md). On Linux the setuid or user-namespace path may be unavailable in containers; Landlock alone is the fallback.

Agent-specific requirements:

- **No ambient cookies.** A fresh context per task, incognito semantics. Playwright: BrowserContexts are "equivalent to incognito-like profiles … completely isolated, even when running in a single browser" (playwright.dev/docs/browser-contexts, accessed 2026-12-30).
- **Credential isolation per session.** Lightpanda: `Session` owns the cookie jar and Web Storage and survives navigation; `App` owns SQLite storage separately (Lightpanda architecture doc). Copy this split: session state never persisted to the shared profile unless the caller asks.
- **Network as a capability**: a renderer reaches the network only through the network process, which "rejects requests that a renderer is not bound to make" (Ladybird ProcessArchitecture.md). With AppContainer, dropping `INTERNET_CLIENT` removes network at kernel level.
- **Memory per session**: no browser enforces a hard per-session cap in-process; put workers in cgroup v2 with `memory.max` and treat OOM kill (exit 137) as a normal session outcome the supervisor retries once.

## 7. Cross-platform packaging in Rust (state at 2026-12)

| Tool | Produces | Gaps |
|---|---|---|
| `cargo-dist` (now "dist", axodotdev) | shell, powershell, npm, Homebrew, **MSI**; tarballs/zips; generates the full GitHub Actions release pipeline (plan → build → host → publish → announce) | Linux flatpak, macOS dmg/app, winget are on the "requested, no timeline" list | axodotdev.github.io/cargo-dist/book/installers (accessed 2026-12-30) |
| `cargo-packager` (crabnebula) | macOS dmg/.app, Linux **.deb, AppImage, Pacman (PKGBUILD)**, Windows NSIS, MSI (WiX), plus updater | no `.rpm` in its README list | github.com/crabnebula-dev/cargo-packager (accessed 2026-12-30) |
| `tauri-bundler` | not assessed here | unknown |

| OS | Recommended artefacts | Requirements / costs |
|---|---|---|
| Linux | static binary tarball + `.deb` (cargo-packager) + AppImage; flatpak later via Flathub | none; AppImage needs no root. Share of users per format: *unknown* |
| macOS | universal binary, `.app`/dmg, Developer ID signed | Apple Developer Program **99 USD/yr** (developer.apple.com membership help, accessed 2026-12-30); notarization required for Developer ID software on macOS 10.15+, and `notarytool`/Xcode 14+ required since 2023-11-01 (developer.apple.com notarizing docs) ⇒ needs macOS CI runners, billed at a premium |
| Windows | MSI (dist or cargo-packager) + winget manifest submitted via `wingetcreate` | winget manifest is a YAML PR to `microsoft/winget-pkgs` (learn.microsoft.com, accessed 2026-12-30) |
| Avoid | WebView2, if the client UI is ours | Evergreen runtime is not bundled: it is installed by an online bootstrapper or offline installer and then auto-updates itself (learn.microsoft.com evergreen-vs-fixed-version, accessed 2026-12-30). A native client binary has no such dependency |

CI cost: GitHub Actions standard runners are free on public repos; on private repos they draw from included compute and then bill, and macOS/Windows consume minutes at higher rates (docs.github.com billing for GitHub Actions, accessed 2026-12-30). Practical matrix: Linux x64 + arm64 on every push; macOS universal and Windows MSI only on tags.

## 8. Recommended approach

1. **Server-shaped binary, not a GUI.** `zotakad` daemon (supervisor + network + session store) and a thin client that speaks the same protocol as agents do. The UI process never hosts a DOM or runs page JS (Ladybird UI does the same).
2. **Worker = one session, one thread, one V8 isolate.** Lazy-load everything except the V8 startup snapshot. Keep one spare worker already initialised (Ladybird/Chromium "spare process") so the common path is attach + navigate, not spawn.
3. **Sandbox each worker** (Linux: namespaces + seccomp-bpf, Landlock when unprivileged; macOS seatbelt + reaper; Windows AppContainer/LPAC). Broker owns spawning because sandboxes cannot fork.
4. **Two-channel IPC**: `postcard` length-prefixed control messages over `interprocess` sockets, plus shared memory for large payloads (`memfd` + `zerocopy`), bounded queues everywhere. `tokio` only in supervisor and network.
5. **Per-session cookie jar and storage by construction**, fresh context by default, nothing shared with a host browser profile.
6. **Hard caps**: cgroup v2 `memory.max` per worker; navigation and script deadlines; worker death (OOM 137 or crash) is an ordinary, retryable session event; daemon is never in the blast radius.
7. **Quality gates**: WPT pass count tracked per commit, differential snapshot compare against pinned Chromium on a URL corpus, cargo-fuzz on every decoder, proptest on serialisation, rr for flakes.
8. **Measure with PSS from `smaps_rollup`,** peak sampled at 100 ms, and publish cold start / TTFB / time-to-first-actionable-snapshot alongside it.

## 9. Unknowns (must be measured on our build, 2026-12-30)

- Resident cost of the first and each additional V8 isolate in our binary (no primary number exists; V8 docs give share-of-renderer, not MB). Measure with PSS after snapshot load, before and after a blank document.
- Which allocator wins for our workload (mimalloc vs tcmalloc vs jemalloc vs system) — evidence is conflicting and workload-specific.
- Whether io_uring or HTTP/3 produce a measurable gain; neither has a published browser measurement.
- Real accessibility-tree divergence between engines; Interop 2026 lists it as an open investigation, so a differential oracle must be built, not borrowed.
- Distribution share of `.deb` vs AppImage vs Flatpak vs AUR, and actual macOS CI runner cost for universal builds; no primary data collected here.
- Whether the `tauri-bundler` path still adds anything over cargo-packager + cargo-dist in 2026.
- Soak behaviour of any agent browser at 100 concurrent sessions over hours: no published dataset exists.
