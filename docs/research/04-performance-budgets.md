# 04 — Performance budgets: defining, measuring, and credibly beating the state of the art

Date: 2026-12-30. Scope: claims "fastest", "least resources", "fewest bugs" for `zotaka-browse` (agent-first browser).
Bugs are out of scope here. Every number below is attributed to who measured it and on what machine; vendor claims are labelled.

## 1. What "fastest / lightest" has to mean for agent workloads

| Metric | Exact definition (start → stop) | Target to claim "fastest/lightest" | Evidence that it is achievable |
|---|---|---|---|
| Cold start, static page | `fork/exec` of the binary → first actionable snapshot returned on stdout (page = example.com-like static HTML, 1 KB, JS not required) | p50 ≤ 20 ms, p95 ≤ 50 ms | Lowest published Chrome-family figure is 77 ms to launch (Playwright, 2026-12-09, shared 4-vCPU Linux VM). 20 ms requires no JS engine init on this path or a pre-forked worker pool |
| Cold start, JS page | spawn → JS executed, DOM settled, snapshot returned (local fixture) | p50 ≤ 100 ms | Lightpanda: 16 ms average per load+extract *after* the process exists (2026-01). Chrome headless shell: ~274 ms per whole process invocation (2026-05-06, M3 Pro) |
| Warm action latency | `click` call sent → DOM mutation visible in the next snapshot (local page) | p50 ≤ 10 ms | Lightpanda 16 ms avg for load+extract incl. two XHRs; no engine publishes click→DOM, so this is a gap we can define |
| Snapshot extraction | DOM ready → snapshot bytes in caller's hands (100 KB HTML / 1 MB DOM) | ≤ 5 ms / ≤ 20 ms | No public baseline exists; triposat shows protocol round trips (47–172 ms for a 40-read walk) are the real cost, not serialization |
| Memory per session | PSS of the whole process tree, idle 1 s after a small page; and peak during a JS-heavy page | idle p50 ≤ 20 MB, p95 ≤ 30 MB; peak ≤ 50 MB | Lightpanda 21.2 MB peak (single page), 27.2 MB (1-process crawl); Obscura 35.1 MB idle PSS; Chromium headless shell 183.8 MB idle PSS |
| Max sessions per GB | floor(1024 / p95 MB per session), at a fixed page set | ≥ 32 sessions/GB (p95 ≤ 30 MB) | Lightpanda: 1000/27.2 ≈ 36/GB (1 process), ~8/GB at 25 procs (123 MB); Chromium ≈ 5/GB idle |
| CPU per navigation | CPU seconds (user+sys) for browser tree ÷ pages, local static fixture | ≤ 1 ms CPU per static page | Lightpanda reports 4.6% CPU peak (ps lifetime average) over a 1.7 s, 100-run bench, i.e. ~0.1 core-s total / ~1 ms per run |
| Throughput | pages/s, static local crawl, 8 vCPU, 25 parallel workers | ≥ 200 pages/s | Lightpanda 933 pages / 4.81 s ≈ 194 pages/s on 25 processes (AWS m5.xlarge) |
| Disk footprint | installed binary + runtime data, one platform | single binary ≤ 30 MiB | Lightpanda 62.4 MiB, servo-fetch 71.6 MiB, chrome-headless-shell 150.5 MiB, curl 0.5 MiB (all 2026-05-06, macOS arm64) |

"Fewest bugs" is not measurable with these; use WPT pass rate over time (a conformance score), not speed tests.

## 2. Published state-of-the-art numbers

### 2.1 Chromium / Playwright (the bar to beat)

| Claim | Number | Who / when | Machine / caveats |
|---|---|---|---|
| Chromium cold start (`--dump-dom about:blank`, fresh profile, to exit) | 1323 ms | Agent Browser Hub, run bench-2026-12-09-01, [methodology](https://agentbrowserhub.com/methodology) | Chromium 159.0.8154.6, shared Linux VM (4 vCPU visible, 7,997 MB) |
| Playwright `chromium.launch()`, full build | 250 ms | same | "
| Playwright `chromium.launch()` default (chrome-headless-shell) | 77 ms | same | "
| Idle memory after small page, full build | 342.5 MB PSS | same | "
| Idle memory, headless shell | 183.8 MB PSS | same | floor for one session |
| Browser memory, live bench | Playwright 423–434 MB, Puppeteer 416–524, Selenium 435–510, raw BiDi 443–532 (5 runs each) | [triposat/browser-automation-bench](https://github.com/triposat/browser-automation-bench) (2026), Chrome for Testing 153.0.8010.47 | Apple M3, 8 cores, 16 GB, macOS 26.6.2; PSS/phys_footprint; spread ~100 MB |
| Scaling contexts in one browser | 431 MB first, +213 MB per context (`431 + 213*(n-1)`, within 1% at n=16); separate browser 410 MB each, 1.8× memory, 2.6× CPU | same | so contexts do not save memory linearly |
| Leak behaviour | new context closed: 510→563 MB flat; reuse one page: 514→689 MB; never-closed context: 708 MB → 6.5 GB by iteration 30 (~200 MB / 3 processes per context) | same | "restart every N pages" is a workaround for unclosed resources |
| Playwright (Python) peak incl. driver | Chromium 1094 MB headed / 706 headless / 690 "minimal"; Firefox 874 / 826 / 770; WebKit 590 / 588 | [datawookie, 2025-06-06](https://datawookie.dev/blog/2025-06-06-playwright-browser-footprint/) | machine and RSS method not stated → treat as relative only |
| Long-run PSS, 8 workers, context per page | 174 MiB idle browser + ~20 MiB per loaded context; 303–336 MiB flat over 1000 pages; reused page climbs to 906 MiB; relaunch 145 ms | [async-concurrency.com, 2026-10-03](https://async-concurrency.com/network-io-protocol-handling/playwright-browser-automation/keeping-headless-browser-memory-bounded) | Playwright 1.63, Python 3.14, headless Chromium; machine unstated |
| Protocol cost per locator read | 47–55 ms walk (raw BiDi), 64–74 ms (Playwright), 77–88 ms (Puppeteer), 158–172 ms (Selenium) for 20 cards × 2 fields | triposat | on the wire; batching 40 reads into one `evaluate` is 21× faster over a 236 ms RTT link |
| Snapshot token cost | 7,719 tokens (Playwright MCP snapshot) vs 641 tokens (targeted evaluate) for books.toscrape; 13,587 vs 1,349 for HN | triposat, `mcp-token-cost.mjs` | token count is a resource too |
| Binary | chrome-headless-shell 150.5 MiB, no non-system deps | [servo-fetch benchmarks, 2026-05-06](https://github.com/konippi/servo-fetch/blob/main/benchmarks/results/published-size.md) | Apple M3 Pro, macOS 26.3 |
| Shared cache vs per-renderer heap | Chromium in-memory cache 32 MB shared across processes; each renderer has its own V8 heap | [Chromium Memory Usage Backgrounder](https://www.chromium.org/developers/memory-usage-backgrounder/) | official, no date on page |
| Headless binary split | `chrome-headless-shell` is a separate product since M132 (Jan 2025); Playwright headless uses it | [chromium/headless README](https://github.com/chromium/chromium/blob/main/headless/README.md), [Playwright release notes](https://playwright.dev/docs/release-notes) | |

### 2.2 The lean competitors (these are who "least resources" must beat)

| Engine | Measured result | Machine / date | Source |
|---|---|---|---|
| Lightpanda, single page load+extract ×100, synthetic local page | 16 ms avg (12–47), 1698 ms total, 21.2 MB peak PSS, 4.6% CPU | AWS m5.xlarge (4 vCPU, 16 GiB, fresh Ubuntu), Chrome 143.0.7499.169, Lightpanda 7b1f157, early 2026 | [BENCHMARKS.md](https://github.com/lightpanda-io/demo/blob/main/BENCHMARKS.md), [docs](https://lightpanda.io/docs/core-concepts/benchmarks) |
| Chrome, same benchmark | 185 ms avg (164–205), 18,551 ms total, 402.1 MB peak PSS, 158.6% CPU | same | same |
| Lightpanda crawl, 933 pages, 1 proc / 25 proc / 100 proc | 51.68 s / 27.2 MB; 4.81 s / 123.0 MB; 5.23 s / 410.2 MB | same. Note: blog says m5.large, BENCHMARKS.md says m5.xlarge — inconsistent | same, [blog 2026-01-27](https://lightpanda.io/blog/posts/from-local-to-real-world-benchmarks) |
| Chrome crawl, 1 tab / 25 tabs / 100 tabs | 1:22.83 / 1.3 GB; 46.70 s / 2.0 GB; 1:09.37 / 4.2 GB | same | same |
| Lightpanda memory, live bench (independent) | 9.6–10.0 MB across 5 runs, forever changing build; DOM node count differs from Chrome on angular.dev (385 vs 485) and vuejs.org (754 vs 619) | Apple M3, macOS 26.6.2 | [triposat](https://github.com/triposat/browser-automation-bench) |
| servo-fetch (Rust + Servo) | 231 ms static-small, 331 ms spa-heavy, 64 MB / 96 MB peak RSS; 8-parallel spa-light 307 ms | Apple M3 Pro, 18 GB, macOS 26.3, 2026-05-06. Author-run, self-declared biased | [benchmarks README](https://github.com/konippi/servo-fetch/blob/main/benchmarks/README.md) |
| chrome-headless-shell, same harness | 274 ms static-small / 314 ms spa-heavy; 328–350 MB peak | same | same |
| Lightpanda, same harness | 295 ms static-small (465 ± 319 ms spa-heavy); nightly | same | same |
| Obscura 0.2.8 | 108 ms "serve start" (to CDP answer), 35.1 MB idle PSS, 16–19 ms per page | shared Linux VM, 2026-12-09 | Agent Browser Hub |
| Servo 0.9.0 | Speedometer 3.1 11.84 (was 7.66 in 0.6.0); 2.68 s per iteration (was 10.65 s); average memory 1,063 MB (was 2,833), peak 1,255 MB (was 4,883) | author laptop, 2026-12-11 | [Servo 0.9.0 release](https://servo.org/blog/2026/12/11/servo-0.9.0-release) |
| Servo, long session | 0.7.0 grew 334 MB → 5.3 GB over 100 pages in one window | reported third party | [servo-agent README](https://github.com/parker-brown-family/servo-agent) |
| Ladybird alpha | 5.63 GiB vs Helium 1.76 GiB on same set (≈3.2×); 2.85 GB PSS vs Chromium 1.28 GB over 5 tabs (≈2.2×) | user reports / blog, Nov–Dec 2026 | [issue #15696](https://github.com/LadybirdBrowser/ladybird/issues/15696) |
| Firefox headless (Playwright) | 770–874 MB peak incl. Python driver | datawookie 2025-06-06 | see above |
| WebKitGTK/WebKit via Playwright | 588–590 MB peak incl. driver | same | same |
| curl (no-JS floor) | 0.5 MiB binary; loopback latency published as "omitted from table" | servo-fetch 2026-05-06 | `published-time.md` |
| V8 isolate cost | startup snapshot ~1.5 MB (2017); creating a context 40 ms → <2 ms desktop after snapshot; lazy deserialization −540 KB per isolate | v8.dev | [lazy deserialization, 2018](https://v8.dev/blog/lazy-deserialization) |

## 3. Benchmark methodology: how memory and time are measured correctly

- **Memory = PSS of the process tree, not summed RSS.** PSS divides each shared page by its sharers ([kernel docs](https://kernel.org/doc/html/latest/filesystems/proc.html)). Read `/proc/<pid>/smaps_rollup` (`Pss:`), or `smem -c pss -P '^name' -t -k`, or the cgroup v2 `memory.peak` / `memory.current` (subtract `inactive_file` page cache). Summed RSS overstated Chromium by 2.3–3.0× (triposat) and 321 vs 174 MiB (async-concurrency). Walking the tree takes tens of ms: sample on a timer, not inside the workload.
- **Fast sampling is mandatory.** Lightpanda's own harness samples every 100 ms with `watch -n0.1`; a 16 ms run can peak between samples. Prefer cgroup `memory.peak` (exact high-water mark) or a 10 ms sampler.
- **Cold vs warm.** Warm OS page cache makes a 70–150 MiB binary start several times faster. Report both: cold (fresh cgroup, `posix_fadvise(DONTNEED)`/drop_caches, cold profile dir) and warm. Never let one engine's binary be paged in while the other's is not.
- **Network.** Loopback server removes DNS/TLS/RTT (every fixture benchmark here does this). Also run with injected 20/60 ms RTT (Toxiproxy or `tc netem`); triposat validated its software proxy within 2% against Toxiproxy. Bytes uploaded matter: 493 KB (Playwright) vs 98 KB (Puppeteer) cost 7% under a 1 MB/s cap.
- **Process model must match.** Lightpanda compares N processes against N tabs of one Chrome; they admit this is not like-for-like. Also compare N Chrome processes and one-browser-many-contexts, otherwise the result is a policy choice reported as an engine difference.
- **Report distributions.** triposat saw browser memory swing 416–532 MB and walk time 9–17% across identical runs; a 1 MB difference was an artifact. Publish median, p95, min–max, N, and raw JSON.
- **Don't benchmark in shared CI.** ±20% wall-clock swings on GitHub Actions (servo-fetch README, citing Bheisler 2019). Benchmark on a pinned bare-metal or dedicated VM and record kernel, governor, CPU model, mitigations.
- **Human-browsing suites are the wrong primary metric.** [Speedometer 3.1](https://browserbench.org/Speedometer3.1/), [JetStream](https://browserbench.org/JetStream/), MotionMark, WebXPRT 4 and Kraken measure JS/DOM/rendering throughput of scripted sites; WPT performance measures conformance. They say nothing about spawn cost, PSS, or click→DOM latency. Report them only as secondary "JS engine capability" columns; do not use them to justify "fastest for agents".
- **Agent benchmarks measure task success and cost, not engine speed.** WebArena (812 self-hosted tasks), WebVoyager (643 tasks, 15 live sites), Online-Mind2Web (300 tasks, 136 sites), [browser-use/benchmark](https://github.com/browser-use/benchmark) (BU Bench V2.1, 200 real-web tasks), AssistantBench, GAIA. Use them for (a) compatibility regression on real sites, (b) wall-clock and tokens per completed task, with the same model and step budget. They legitimately belong in the "fewest bugs / usable" claim, not the engine claim.
- **Existing agent-browser harnesses (2025–2026) to reuse or beat:** triposat/browser-automation-bench (Linux PSS inside cgroup, `cgmemtime`, on-wire protocol counting, token cost), [servo-fetch/benchmarks](https://github.com/konippi/servo-fetch/blob/main/benchmarks/README.md) (hyperfine, 3 axes, sibling-process memory), [Lightpanda agent-benchmarks](https://github.com/lightpanda-io/agent-benchmarks) (accuracy + cost per task). None yet publishes cold-start + PSS + click→DOM across engines on one machine with a pre-registered protocol.

## 4. Reality check: what a from-scratch engine really costs

- **"50 MB per session, 20 ms cold start" is not a differentiator.** Lightpanda already peaks at 21–27 MB and Obscura idles at 35 MB; servo-fetch peaks at 64 MB. 50 MB loses to Lightpanda. The defensible target is **≤ 20 MB PSS idle (p50), ≤ 30 MB p95, ≥ 32 sessions/GB**.
- **20 ms cold start is ~4–5× below the lowest published launch/serve-start** (77 ms headless-shell launch, 108 ms Obscura serve-start, 274 ms whole-process render, 1323 ms full Chromium cold start). It is reachable only if: single small binary, no JS engine init on the static path, no profile/disk setup, allocator arenas small at startup (mimalloc keeps pages), and lazy snapshot loading. If we need a JS engine per cold process, expect 50–100 ms; hide it with a pre-forked pool and publish "warm worker" latency separately.
- **Warm-worker pool is the cheapest win.** Chrome's own relaunch is 145 ms; Obscura's server start is 108 ms; so a pool of 8–25 pre-spawned workers makes measured "latency to snapshot" the only number users feel, and it still costs the idle PSS per worker.
- **Memory is dominated by the JS heap + DOM, not the parser.** V8 context from a snapshot is <2 ms and its snapshot is ~1.5 MB, but Chromium's per-context cost is ~213 MB because of the full process stack, not the JS heap alone. A Rust fetch+HTML parse of a 1 MB article with html5ever/tree is a few MB and a few ms (no published isolated number — unknown).
- **Do not attach "fewest bugs" to benchmark wins.** Servo tracks and publishes WPT pass rates ([servo.org/wpt](https://servo.org/wpt/)); a fast engine that fails pages costs more in task failures than a 20 ms latency win saves, so the reliability claim rests on WPT, not on this file.

## 5. Low-level Linux perf levers worth planning for

| Lever | Measured gain (source) | When to use it | Risk |
|---|---|---|---|
| mimalloc (or snmalloc/jemalloc) | Vendor suite of 28 benchmarks: outperforms jemalloc, tcmalloc, Hoard and "often uses less memory" ([README](https://github.com/microsoft/mimalloc), v3.7.3, 2026-12-22). Gains are workload-specific; no single universal % | Long-lived worker processes handling many sessions; keeps RSS from growing | Won't fix a cold-start problem; 0.2% metadata, eager page purging |
| PGO | Chrome Android reports 9–10% from PGO profiles ([FOSDEM 2025 slides](https://archive.fosdem.org/2025/events/attachments/fosdem-2025-5253/chromium-on-android-how-we-doubled-speedometer-developed-the-loadline-benchmark/slides/238248/FOSDEM_Ch_zhl1ym2.pdf)) | JS/parser hot code, startup path | Needs representative workload; retrain on each major change |
| BOLT (post-link layout) | Up to 20.41% on top of FDO+LTO in the original paper ([arXiv 1807.06735](https://arxiv.org/pdf/1807.06735)) | Final release binary after PGO | Build-time only; fragile to code churn |
| ThinLTO / LTO | Chrome ships ThinLTO in official builds ([Chrome blog 2024-12](https://blog.chromium.org/2024/12/doubling-speedometer-scores-android.html)); no isolated figure | Release builds | Build time, memory |
| mold linker | 2.4–16.1× faster than lld, up to 112× vs GNU ld ([arXiv 2608.23228](https://arxiv.org/abs/2608.23228), 2026); links Node in 0.11–0.49 s vs 2.52 s → only developer velocity | CI/dev iteration, not runtime | None for runtime |
| io_uring | Modest when swapped into an existing epoll design (1.06×, 1.10×, [arXiv 2512.04859](https://arxiv.org/html/2512.04859v3)); bigger in designs built around it | Defer until the fetch layer is profiled; our latency is single-page, not 50k streams | Complexity, seccomp/kernel version |
| THP / huge pages / `MAP_POPULATE` | THP demos show 12–16% on memory-latency-bound code ([repo](https://github.com/deepindeepsea/transparent-hugepages-demo)); [FoundationDB forum](https://forums.foundationdb.org/t/transparent-huge-pages-performance-impact/1398) 274k→311k reads/s (+13.6%), old; `MAP_POPULATE` no credible browser measurement found | Only for large heaps in long-lived workers (`madvise`, not `always`) | `always` increases RAM and tail latency; `MAP_POPULATE` raises cold-start work |
| Pre-forked worker pool / server mode | Replaces 77–145 ms process spawn with an IPC hop; Chrome relaunch 145 ms, headless-shell launch 77 ms, Obscura serve 108 ms | Default deployment for agents; keep a one-shot mode for CLI | Idle workers cost their PSS |
| JS startup snapshot / code cache | 40 ms → <2 ms per context desktop; −540 KB/isolate ([v8.dev](https://v8.dev/blog/lazy-deserialization)) | If we embed a JS engine | Snapshot must be rebuilt per release; cold data still paged in |
| HTTP cache, compression | No engine-level measurement found here; triposat shows protocol and upload size materially move wall time (493 KB vs 98 KB = 7%) | Cache DNS/TLS session tickets, HTTP/2 connections, avoid re-uploading cookies | Stale-cache correctness; shared cache breaks session isolation |

## 6. How to prove the claims publicly

1. **Harness first, claims second.** One repo, `bench/`, with: pinned versions + sha256 of every binary, Docker images per engine, a local fixture server (static, article, SPA, form, 5000-node DOM), fixed machine spec, and `./bench --json` producing raw per-run samples. Publish the raw JSON, not just summaries. Precedent: Lightpanda publishes `/usr/bin/time -v` raw output and the chromedp crawler; servo-fetch publishes per-fixture results with the host spec in every file; triposat makes the whole repo re-verifiable with `verify-all.sh`.
2. **State the claim as a conditional, falsifiable sentence.** e.g. "On a 4-vCPU Ubuntu 24.04 host, warm page cache, local fixtures, `zotaka-browse` 0.x returns a snapshot of a 1 KB static page in p50 X ms at p50 Y MB PSS, versus chrome-headless-shell 77–274 ms and 184 MB." Every clause maps to a row in the table.
3. **Invite the counter-benchmark.** Ship a "run this against your favourite browser" image; commit to re-running when a competitor publishes. Do not run the comparison in shared CI; tag the machine.
4. **Report the unfavourable axis.** Lightpanda lost points on GAIA when swapped under agent-browser (81.1% vs 84.9%) and said so; Servo publishes WPT failures alongside Speedometer. Credibility comes from publishing the axis that lost.
5. **Prior art to imitate rather than a "vendor benchmark":** TigerBeetle's published benchmark code and hardware claims, reproduced by third parties on Apple Silicon with Podman; Servo's monthly public benchmarks on dedicated servers; Lightpanda's decision to publish the protocol caveats ("different parallelism models", "single test machine"). What all three avoid: synthetic-page-only claims, unlabelled vendor measurements, a single mean with no N.

## 7. Unknowns (do not quote anything here as fact)

- **No published click→DOM latency** for Chrome, Lightpanda, Servo or Firefox on a scriptable workload. Our action-latency target is a proposal, not a measured gap.
- **No published snapshot/extraction time** isolated from page load, for any engine.
- **No curl/lynx/w3m latency numbers** in servo-fetch's published tables (curl is noted as the no-JS floor, omitted). The true static floor is unmeasured here.
- **Firefox headless and WebKitGTK** have only driver-inclusive memory numbers (datawookie, machine unstated); their cold-start and PSS-under-cgroup figures are unknown.
- **Servo per-tab memory under a controlled harness** is unknown; published figures are Speedometer runs (1,063 MB avg) and a third-party report of growth to 5.3 GB.
- **Ladybird** numbers are user reports from GitHub/HN, not a benchmark.
- **V8 cost of an isolate without a snapshot** in 2026 is not restated by v8.dev; the 40 ms → 2 ms figure is 2018.
- **MAP_POPULATE, LTO alone, and HTTP cache** gains for this workload: no credible measurement found.
- **Lightpanda's machine** is stated as AWS m5.large in the blog and m5.xlarge in BENCHMARKS.md; its benches exclude process start-up (browsers pre-started) and use a proprietary demo site.
