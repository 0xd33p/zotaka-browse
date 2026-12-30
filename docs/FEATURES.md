# Features

> **Scope:** Feature acceptance checklist: what the product does, how to try it, and what must happen. Tick a feature only after trying it against the code; maintenance rules live in [AGENTS.md](../AGENTS.md#documentation-maintenance).

What the product does, for acceptance. Each row says what to do and what must happen. Checked against the repo on 2026-12-30: the walking skeleton builds, `zotaka open` returns a Snapshot through a per-session worker, styled fixtures expose computed styles and layout boxes, page JavaScript runs in V8 from a startup snapshot with events and form controls, timers, layout APIs and observers, ES modules, import maps, `import.meta`, `fetch`, XHR, `AbortController`, typed page errors, a watchdog, and a heap cap, `act` runs Ref-addressed batches with Settle, deltas, revisions, actionability errors, real input event ordering with trusted user-agent events, GET and POST form submission with Fetch redirect semantics, fetch/XHR POST bodies with Session cookie updates, multipart upload with `upload` Action and `FormData`, ref-less `back`/`forward`/`reload` history Actions with per-Page document history, `wait`, `observe`, `read`, `find`, `screenshot` (with `--annotate` labels mapped to Refs and PNG images fetched only while rasterizing), and the `console`/`network`/`download` diagnostics work through the protocol and CLI with documented retention limits, per-session cookies with SameSite, Secure, `__Host-`/`__Secure-`, Web Storage, and history persist across reloads and back/forward and stay isolated across sessions; with `--state-dir`, cookies and localStorage save on reap, `session.close`, and Daemon stop, reload into a matching Session before first navigation, and move between Sessions through typed `state.export`/`state.import` verbs and `zotaka state export`/`import` (incognito by default, nothing read or written without `--state-dir`, files owner-only 0600, malformed files warned without secrets), local SSR login with CSRF and cookie session works end-to-end, the sessions and isolation rows are built, the `zotaka-app` watch window is built, auto-starts the Daemon on launch, and is visually verified on X11, the tarball, `.deb`, and AppImage build and the `.deb` was installed and launched from its desktop entry on a clean Ubuntu 24.04 container on X11 (Wayland visual check blocked on the dev host without a compositor; installed size 67.29 MiB over the 30 MiB budget), the MCP adapter (`zotaka-mcp`) exposes five tools over stdio and Streamable HTTP with structured content, a per-session header, and a tool selector, and the bench harness records pinned-Chrome baselines; the remaining rows are not built. Tick a row only after trying it.

✅ in the code · 🟡 partly · ❌ not built.

The product is Zotaka Browse: a Linux-only browser for AI agents. An agent drives a `Session` through the five-verb protocol (`snapshot`, `act`, `wait`, `observe`, `read`) from the `zotaka` CLI or the MCP adapter, while a human watches in the `zotaka-app` window: the action timeline, the rendered page, and which element the agent is clicking or typing into. The own Rust engine parses HTML, cascades CSS, lays out the page, and runs page JavaScript in V8; it paints nothing unless a screenshot is requested or a human is watching.

## Snapshot and page model

Code: `zotaka-core`, `zotaka-js`, `zotaka-daemon`

| | Feature | Try it | Accept when |
| --- | --- | --- | --- |
| ✅ | Static page snapshot | `zotaka open http://localhost:PORT/fixture.html`, then `zotaka snapshot` | Compact text tree of the accessibility tree with refs, URL, title, and a generation; no JS needed |
| ✅ | Styled page layout in snapshot | Open a styled fixture, take a snapshot | Snapshot shows computed color, font size, display, and layout boxes resolved from the cascade; script `getComputedStyle` returns the same values |
| ✅ | JS-mutated DOM | Open a fixture whose inline script rewrites the body and sets the title | Snapshot reflects the post-script DOM and title; inline and external `<script src>` run, with external scripts fetched through the daemon broker |
| ✅ | Script timers, promises, and typed page errors | Open a fixture with `setTimeout`, a promise, `queueMicrotask`, and a throwing script | Microtasks run before timers in order; script errors appear as typed `pageErrors` JSON (`kind`, `message`, `source`, `line`, `column`) |
| ✅ | JS watchdog and heap cap | Open a busy-loop fixture and an allocating fixture with `--script-timeout-ms` and `--js-heap-max-bytes` | Busy loop stops within the deadline with a typed `timeout` page error; heap exhaustion returns a typed `heap_limit` page error; the Worker stays alive (same PID, no worker crash) and the Page stays usable |
| ✅ | Layout APIs for scripts | Run a fixture using `getBoundingClientRect`, `getComputedStyle`, `ResizeObserver`, `IntersectionObserver`, `requestAnimationFrame`, `matchMedia` | Each fires with real geometry; layout re-computes after style and DOM mutations; no `ResizeObserver is not defined`-class failure |
| ✅ | ES modules and fetch | Open a fixture SPA that imports a module, fetches JSON, and renders a list; exercise import maps, `import()` and `AbortController` against fixtures | The list appears in the snapshot; module and fetch errors surface as typed page errors (`syntax_error`, `unsupported`, `network`, `exception`); an aborted fetch rejects with the abort reason |
| ✅ | Fetch/XHR POST and file upload | Run `fetch-post.html`, `xhr-post.html`, `upload.html`, and `fetch-upload.html` fixtures; use an `upload` Action with absolute file paths, then submit a multipart form or `FormData` fetch | `fetch`/XHR accept string, `URLSearchParams`, and `FormData` bodies with default content types; response `Set-Cookie` updates the Session jar; unsupported methods/body types fail typed; `input.files` and `FormData(form)` include selected files; multipart requests report filename, content type, byte length, and hash; missing/directory/oversized/over-quota uploads fail typed; file bytes stay out of snapshot, console, network, and event logs |
| ❌ | Shadow DOM and MutationObserver | Open a fixture with a custom element and a MutationObserver-driven counter | Snapshot shows shadow content; observer callback ran once |
| 🟡 | Snapshot compaction | Snapshot a 600-row table page with defaults, then with `--interactive --visible`, then `--depth 3` | Default never dumps the whole tree; options cut the output as documented (protocol options exist; CLI flags are not exposed yet) |
| ✅ | `find` | `zotaka find Save --json` on the find fixture, then `find --role listitem` and `find --role bogus` | Matches include ref, role, name, line, and surrounding context; unknown roles and malformed queries return typed errors |
| ✅ | Screenshot rasterizer | `zotaka screenshot --out shot.png` on the styled fixture and the screenshot fixture with an `<img>` | `1280×800` PNG with backgrounds, borders, text, and image pixels on the Snapshot boxes; images fetch only on screenshot; `session.status` `paints` stays 0 through snapshot/act and increments per screenshot |
| ✅ | Annotated screenshot | `zotaka screenshot --annotate --out shot.png --json` on a fixture with a link, button, and input | Numbered labels sit on the interactive boxes; JSON carries `annotations` `{number, ref, role, name, box}` whose refs match Snapshot refs; non-annotated output returns `annotations: []` |
| 🟡 | Vision fallback | `zotaka screenshot --annotate` on a canvas page | Annotated image with numbered labels mapped to refs works on the fixture; snapshot does not yet state the tree is incomplete for canvas pages |

## Actions and waits

Code: `zotaka-core`, `zotaka-js`, `zotaka-protocol`, `zotaka-daemon`, `zotaka-cli`

| | Feature | Try it | Accept when |
| --- | --- | --- | --- |
| ✅ | Ref lifecycle | Snapshot, click a ref, navigate, use the old ref; remove a node then use its old ref | Stale refs (previous generation, detached, unknown) fail with typed error `stale_ref` and the current generation; malformed refs fail `malformed_request`; refs are never recycled across navigation or worker respawn |
| ✅ | Action batch | `zotaka act` a batch on the form fixture (`actions-form.html`): fill two fields, select, check a box, click submit; or act on `actions-post.html`, `actions-events.html`, `events-order.html`, and `actions-delta.html` | Ops (click, type, select, check, hover, scroll, key, navigate, upload, back, forward, reload) run in order; the first failure stops the batch and reports the state reached in `error.state`; success returns delta, URL, title, generation, revision, `settled`, `pendingRequests`, `pageErrors`; GET form submit serializes successful controls and navigates; POST form submits `application/x-www-form-urlencoded` with enabled named controls, hidden inputs, and the clicked submitter while excluding disabled controls; 301/302/303 turn POST into GET without a body and 307/308 preserve method and body, with cookies from every hop applied before the next request; handler errors and rejections become typed page errors |
| ✅ | Input fidelity and event order | Run `zotaka act` on `events-order.html`: type, key, click, select, check, click checkbox/radio, and press Enter in a text field; use a script-created event probe | Click dispatches pointer/mouse over, enter, down, up, and click plus focus/blur changes; key dispatches keydown/keypress/keyup; type dispatches input/change; Enter submits the text field's form after key events and keyup; checkbox, radio, and select update state and fire input/change; Action-generated events report `isTrusted: true` and script-created events report `isTrusted: false` |
| ✅ | History navigation | Open `history-doc-a.html`, navigate to `history-doc-b.html`, then act `back`, `forward`, and `reload` without refs; navigate through a redirect and between `history-reset-a.html`/`history-reset-b.html` | Daemon records document history from opens, navigations, redirects (final URL), and reloads; `back`/`forward` re-fetch target URLs into fresh generations with old refs failing `stale_ref`; `reload` re-fetches the current URL; cookies and session storage survive; single-document `pushState`/`replaceState`/`popstate` still works and resets on document navigation |
| ✅ | Actionability and settle | Click a covered button, a disabled/aria-disabled/fieldset-disabled button, and a button that triggers a slow fetch; run with `--settle-quiet-ms`/`--settle-timeout-ms` | Covered fails `covered`; disabled fails `disabled` before any event; after each action Settle waits for in-flight broker requests plus the quiet window (default 25 ms, timeout 5000 ms) and returns `settled: false` when the timeout wins, never after a fixed sleep; slow-fetch fixture returns only after its fetch delay plus the quiet window |
| ✅ | `wait` conditions | Wait for a selector, a text, a text to disappear, network quiet, and a state expression | Each resolves or times out with a typed `timeout` error and the pending requests listed |
| ✅ | `observe` delta | `observe --since <revision>` after an action | Delta lists actions, navigations, console and network events since the revision, and is empty when nothing changed |
| ✅ | `read` | `zotaka read` on an article page | Markdown or visible text without refs; no snapshot overhead |
| ✅ | Session state | Open a fixture that sets cookies via headers and `document.cookie`, `localStorage`/`sessionStorage`, and `history.pushState`, then reload via `location.reload()` or `zotaka open` with the same session; run `zotaka cookies --json` and `zotaka storage --json`; open a fresh session | Cookies (attributes included; HttpOnly hidden from `document.cookie`), storage, and URL/history state persist across reload and worker respawn; a fresh session shares none of it; SameSite distinguishes same-site from cross-site subresource and top-level requests and omits Lax on cross-site POST; Secure, `__Host-`, and `__Secure-` rules apply with localhost treated as a secure context; `popstate` fires on history traversal; both JSON commands print the typed session state |
| ✅ | Persistent Session state | Start `zotakad --state-dir DIR`, log in on `login.html`, stop the Daemon, restart it with the same state dir, and open `protected.html` in the matching Session; also export with `zotaka state export --out profile.json`, import into a second Session with `zotaka state import profile.json --session ID`, and start with a malformed `<session>.json` in the state dir | Cookies and localStorage save on idle reap, `session.close`, and Daemon stop with owner-only 0600 files and load before the first navigation; the protected page is reachable without re-login and localStorage is present while old sessionStorage and history are not restored; incognito mode without `--state-dir` reads and writes nothing; export/import return typed documents and apply cookies under existing rules; malformed load files are ignored with a `daemon.status` warning that logs no secrets, malformed imports fail typed `malformed_request`, and the Daemon stays up |
| ✅ | Diagnostics | `zotaka console`, `zotaka network`, `zotaka download` | Typed JSON with request ID, status, timings; retention limits documented and enforced |

## Sessions and isolation

Code: `zotaka-daemon`

| | Feature | Try it | Accept when |
| --- | --- | --- | --- |
| ✅ | One worker per session | Open two sessions in parallel and inspect processes | Two worker processes, each three threads (IPC, isolate, watchdog), each with its own cookie jar and one V8 isolate per Page created from the embedded startup snapshot |
| ✅ | Warm spare | Start the daemon, open a session, time the first snapshot | A pre-spawned worker absorbs the session; `daemon.status` reports warm and cold starts separately |
| ✅ | Sandbox | Inspect a worker under `cat /proc/PID/status` and `session.status` | Worker runs under user/PID/network namespaces + Landlock + seccomp-bpf (or records Landlock+seccomp degradation where namespaces are unavailable); file open outside its empty allowlist and file/socket/exec syscalls are denied; spawning happens only in the daemon |
| ✅ | Crash isolation | `kill -9` a worker mid-session | Daemon stays up; the session returns a typed retryable `worker_crashed` error; one retry respawns and succeeds |
| ✅ | OOM handling | Run a page under cgroup `memory.max` and exceed it | Worker is OOM-killed (signal 9); daemon reports typed retryable `worker_crashed` with `retry_after`, no leaked worker or cgroup, retry succeeds |
| ✅ | Quotas | Cap tabs per session, idle timeout, memory, disk | Exceeding tabs/disk returns typed retryable `quota_exceeded` with `retry_after` (OOM returns `worker_crashed` with `retry_after`); idle sessions are saved to state then reaped |
| ✅ | Soak | Open 1000 sessions over one run, closing each (`cargo test -p zotaka-daemon --test soak -- --ignored --nocapture`) | No leaked worker processes, memory flat, p95 session worker PSS within budget |

## Loading and compatibility

Code: `zotaka-core`, `zotaka-daemon`

| | Feature | Try it | Accept when |
| --- | --- | --- | --- |
| ✅ | Login on an SSR/MPA site | Drive the local login fixture (`login.html`): hidden CSRF field, POST, 303 redirect with `Set-Cookie`, protected account page; try wrong credentials and reload | Login succeeds through `act`, the redirect is followed with the login cookie applied, the Snapshot shows the authenticated account page, wrong credentials show the login error, reload keeps the session, and `cookies`/`storage` reflect the login state |
| ❌ | Simple React/Vue SPA | Open a local React fixture that fetches JSON and routes | Rendered list and route change visible in snapshot |
| ❌ | TLS/HTTP2 parity | Compare ClientHello and HTTP/2 settings against pinned Chrome | Cipher suites, ALPN, stream counts, and header order match Chrome's profile |
| ❌ | CSP/CORS | Open fixtures with CSP headers, CORS preflight, COOP/COEP | Same pass/fail as Chrome for the tested fixtures; blocked resources reported |
| ✅ | Legacy charset decoding | Open the windows-1252, ISO-8859-1, UTF-16LE, meta-only, fallback and invalid-UTF-8 fixtures; open a page whose external script and `fetch` response use windows-1252 | Titles, Snapshot, and `read` show decoded text (`€`, `é`, `ï`, `ç`, and `U+FFFD` for malformed UTF-8) without `parse_failed`; subresource script and fetch text decode by BOM/Content-Type charset with UTF-8 fallback; a normal page mentioning CDN/CAPTCHA vendors loads as content |
| ✅ | Honest request headers | Open `/request-headers` and a page that fetches `/echo-headers`; restart the daemon with `--accept-language fr-FR,fr;q=0.8` | Navigation and subresource requests carry `User-Agent: ZotakaBrowse/<version>`, `Accept: text/html,...`, and `Accept-Language: en-US,en;q=0.9` (or the flag value); no Chrome/Mozilla/Safari identity is claimed |
| ✅ | Anti-bot reporting | Open Cloudflare/Turnstile, DataDome, Akamai, HUMAN/PerimeterX and reCAPTCHA challenge fixtures on 200/403/429, non-challenge 403/429 fixtures, ordinary login/article pages with CAPTCHA widgets or vendor mentions, and a Cloudflare-hosted beacon page | Challenge fixtures return typed `needs_human` with `reason: "challenge"` and the vendor in CLI JSON and MCP `structuredContent`, and leave the Page inspectable via Snapshot; non-challenge 403/429 stay `fetch_failed`; ordinary login/article/beacon pages load as content; no stealth, UA spoofing, or CAPTCHA solving |
| ❌ | Chrome compatibility backend | Start daemon with the opt-in backend and open a page failing on the own engine | Page served by `chrome-headless-shell`, clearly labelled, not default, never silently |
| ❌ | Service worker omission | Open a site that registers a service worker | Typed "not supported" error in page errors, rest of the page usable |

## Desktop app and watching

Code: `zotaka-app`

| | Feature | Try it | Accept when |
| --- | --- | --- | --- |
| 🟡 | Window opens from app menu | Install the `.deb` / AppImage, launch Zotaka from the menu | Window opens on X11; icon and app-menu association work (`app_id` matches `.desktop` basename and icon); window position is not persisted; the app auto-starts the Daemon when the socket is missing. Visually verified on X11 (clean Ubuntu 24.04 container `.deb` launched via its desktop entry, tarball, and AppImage), Wayland visual check blocked on the dev host with no Wayland compositor |
| ✅ | Session list and connect | Start daemon with two sessions | App lists both sessions; selecting one connects over the daemon socket (integration-tested with two sessions; visual check on X11 showed the list and `--session` connection) |
| 🟡 | Watch a session | Agent runs `open` + `act`; open the session in the app | Viewport shows the rendered page (tiny-skia); timeline shows each action with target role/name, URL, status, and duration; last acted element highlighted. Visually verified on X11 on Ubuntu 24.04 base (`xwd` window capture: rendered fixture, timeline rows after `act`, highlight box on the acted button, `app_id`/WM_CLASS `zotaka-app`, no persisted window files); Wayland visual check blocked because the dev host has no Wayland compositor (build enables both `wayland` and `x11`) |
| ❌ | Live frames while watching | Keep the session open in the app; agent navigates and clicks | Frames update at 5–10 fps, latest-frame-wins, no queue growth when the viewer stalls; CPU only while a human watches |
| ❌ | Takeover | Toggle takeover and click/type in the viewport | Input maps through the letterboxed image rect to page coordinates; page receives the events; agent pause/resume is explicit |
| ❌ | Failure recording | Watch a session that ends in an error | Event timeline stays readable; failure snapshot/screenshot available |

## Agent surfaces

Code: `zotaka-cli`, `zotaka-daemon`, `zotaka-mcp`

| | Feature | Try it | Accept when |
| --- | --- | --- | --- |
| 🟡 | CLI one-shot | `zotaka open`, `snapshot`, `act`, `wait`, `observe`, `read`, `find`, `screenshot`, `console`, `network`, `cookies`, `storage`, `state export`, `state import`, `download`, `watch` | Each is one short command against a running daemon; `--json` returns typed errors with `code`, `retryable`, `session`, `generation` (`watch` is not built yet) |
| ✅ | MCP adapter | Run `zotaka-mcp` over stdio or `zotaka-mcp --http 127.0.0.1:PORT`; send `initialize` (2025-11-25) or modern 2026-07-28 `_meta`; pass `X-Zotaka-Session` over HTTP and `--tools` to expose a subset | 5 default tools (`browser_snapshot`, `browser_act`, `browser_wait`, `browser_read`, `browser_screenshot`); `structuredContent` equals the CLI `--json` protocol result; HTTP header routes to the right Session; tool selector lists only the subset and rejects hidden tools; `browser_screenshot` returns a PNG image block |
| ❌ | CDP endpoint | Point Playwright at the endpoint URL | A basic navigate/snapshot/click script runs unmodified; unsupported commands fail with a clear CDP error |
| ❌ | Protocol errors | Send malformed JSON and an unknown verb | Typed error reply, daemon and worker still alive |

## Build, release, and quality

Code: repository root

| | Feature | Try it | Accept when |
| --- | --- | --- | --- |
| ✅ | Benchmark harness | `./bench --json` against pinned `chrome-headless-shell` and zotaka | Raw per-run JSON, machine spec in every result, PSS of the process tree, cold and warm runs separate; works outside shared CI |
| 🟡 | Performance budgets | Run the bench suite on a pinned host | Mini run published in [ARCHITECTURE.md](ARCHITECTURE.md#9-roadmap--budgets): static cold start 79.6 / 51.2 ms and PSS 24.6 / 25.5 MiB (PSS p50 target 20 MB), static throughput 47.3 / 46.6 pages/s trailing Chrome 69.3 / 69.9, binary size 100.48 MiB in the mini run (current release binaries 101.50 MiB; distribution binaries 67.28 MiB, `.deb` installed 68,900 KiB / 67.29 MiB) over the 30 MiB budget (V8 static link plus the eframe/wgpu app); pinned-host baseline still open |
| ❌ | WPT tracking | Run the WPT subset job | Pass count and failure classes published per commit; trend diff in the report |
| ❌ | Differential vs Chromium | Run the differential harness on the fixture corpus | DOM text, accessibility tree, and layout boxes compared with pinned Chromium; differences listed |
| ❌ | Fuzzing and property tests | `cargo fuzz` targets and proptest suite in CI | CSS parser, protocol decoder, and image decoders have fuzz targets; round-trips have property tests |
| 🟡 | Packaging | `packaging/build.sh`, `packaging/verify.sh`, install the `.deb` on a clean Ubuntu 24.04 | Tarball, `.deb`, and AppImage build; `.deb` installs on clean Ubuntu 24.04 and launches from the desktop entry with the Daemon auto-started and icon present; AppImage runs on X11; Depends has no GTK/WebKit/Electron; installed size 68,900 KiB (67.29 MiB) is over the 30 MiB budget because of the 53.07 MiB static V8 worker (shortfall published in ARCHITECTURE §9); Wayland visual check blocked on the dev host |
| ❌ | CI | Push to a branch | Rust fmt/clippy/test and Commitlint run (bench never runs in shared CI); merge keeps compliant commit headers |

## Acceptance checklist

- [x] A static fixture page opens with `zotaka open` and returns a compact snapshot with refs, generation, URL, and title.
- [x] Two sessions run in separate workers; `kill -9` on one leaves the daemon up and the session retryable; worker sandbox posture is visible from `/proc`.
- [x] A styled fixture page exposes computed style and layout boxes to the snapshot.
- [x] `screenshot` renders a `1280×800` PNG whose backgrounds, borders, and text pixels sit on the Snapshot boxes.
- [x] `screenshot --annotate` labels interactive elements with numbered badges on their boxes and returns the number-to-Ref mapping matching Snapshot refs.
- [x] An `<img>` fixture renders at its layout box; image bytes are fetched only during screenshot and recorded as `kind: "image"` in network diagnostics.
- [x] Running `snapshot` or `act` alone never paints: session and daemon `paints` counters stay 0 until `screenshot` runs.
- [x] A JS page mutates the DOM; the snapshot shows the result; a page error surfaces as typed JSON.
- [x] Script timers, promises, and microtasks run in order; a busy-loop script is stopped by the watchdog within its deadline with the Page still usable; JS heap cap exhaustion returns a typed page error without crashing the Worker; the isolate loads from the startup snapshot and the bench records page creation time.
- [x] A fixture using `getBoundingClientRect`, `getComputedStyle`, `ResizeObserver`, `IntersectionObserver`, `requestAnimationFrame`, and `matchMedia` runs without API errors and reports layout changes after style and DOM mutations.
- [x] A fetch-driven SPA fixture renders its list; ESM imports resolve (import maps, dynamic `import()`, `import.meta`, `fetch`, XHR, and `AbortController` work; module/fetch failures are typed page errors).
- [x] Refs from an earlier generation fail with `stale_ref`; a fresh snapshot's refs act correctly; refs never recycle across navigation or worker respawn, and covered/disabled targets fail typed while batches stop with the state reached.
- [x] An `act` batch fills fields, selects, checks a box, and submits a GET form; the result carries delta, revision, URL, title, settle, pending requests, and page errors without reprinting the whole tree.
- [x] Actions produce ordered trusted pointer/mouse, focus/blur, keyboard, input/change, and submit events; script-created events stay untrusted; Enter in a text field submits its form.
- [x] Ref-less `back`, `forward`, and `reload` Actions re-fetch document history entries into fresh generations, invalidate old refs, preserve cookies and session storage, and reset single-document history on document navigation.
- [x] A POST form submits a urlencoded body with hidden and submitter fields; redirects follow Fetch semantics for 301/302/303 and 307/308 with cookies from every hop; an SSR login fixture logs in, rejects wrong credentials, and keeps its session on reload; cookie `Secure`, `__Host-`, `__Secure-`, and cross-site POST SameSite rules hold.
- [x] `fetch` and XHR post string, `URLSearchParams`, and `FormData` bodies with default content types and response cookie updates; an `upload` Action exposes `input.files`, multipart form and `FormData` fetch submissions deliver filename, content type, byte length, and hash, and invalid or oversized uploads fail typed without leaking file bytes.
- [x] `wait`, `observe`, and `read` behave as specified against the fixtures.
- [x] Cookie, storage, and history persist in a session and are absent from a fresh one.
- [x] With `--state-dir`, a logged-in Session's cookies and localStorage save on idle reap, `session.close`, and Daemon stop with owner-only 0600 files, load before the first navigation after a Daemon restart so the protected page is reachable without re-login while old sessionStorage is empty, and move between Sessions through `state.export`/`state.import` and CLI `state export`/`import`; incognito mode reads and writes nothing, malformed saved files are ignored with a non-secret `daemon.status` warning, and malformed imports fail typed without crashing the Daemon.
- [ ] Two sessions run in separate workers; `kill -9` on one leaves the daemon up and the session retryable.
- [ ] `zotaka-app` opens on Wayland and X11, lists sessions, shows the rendered page, the action timeline, and the highlight of the last action. (X11 visually verified; Wayland visual check blocked on the dev host with no Wayland compositor.)
- [ ] Packaging installs and launches from the desktop menu on Ubuntu 24.04. (Clean Ubuntu 24.04 container `.deb` install and desktop-entry launch verified on X11 with Daemon auto-start; tarball and AppImage run on X11; Wayland visual check blocked on the dev host; installed size 67.29 MiB over the 30 MiB budget.)
- [x] `bench --json` produces reproducible numbers against pinned `chrome-headless-shell`; the machine spec is in every result.
- [x] Legacy windows-1252, ISO-8859-1 and UTF-16LE fixtures decode without `parse_failed`; Snapshot and `read` show the correct text, and malformed UTF-8 decodes with replacement characters.
- [x] Navigation and subresource requests carry `User-Agent: ZotakaBrowse/<version>`, an HTML `Accept`, and a configurable `Accept-Language` default without claiming a Chrome identity.
- [x] Cloudflare/Turnstile, DataDome, Akamai, HUMAN/PerimeterX and reCAPTCHA challenge fixtures return typed `needs_human` with `reason: challenge` and vendor metadata, keep the Page inspectable, and non-challenge 403/429 stay `fetch_failed`.
- [ ] WPT subset, differential harness, and fuzz targets run in CI and publish their results.
- [x] MCP adapter exposes the five tools over stdio and Streamable HTTP with structured content, per-session header, and tool selector; results match the CLI for the same Session state.
- [ ] CDP endpoint runs a Playwright smoke script.
