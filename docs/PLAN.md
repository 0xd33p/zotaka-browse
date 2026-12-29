# zotaka-browse — Kế hoạch kỹ thuật (v0, 2026-12-30)

Mục tiêu sản phẩm: trình duyệt cho AI Agent — nhanh nhất, nhẹ nhất, ít lỗi nhất.
Người chỉ ngồi xem agent click/nhập gì trên giao diện của mình (không phải người duyệt web).
**Nền tảng: chỉ Linux** (Windows/macOS đã bỏ khỏi phạm vi, 2026-12-30).

Nguồn: `docs/research/01..04` (dẫn nguồn có ngày, 2026-12-30).

## 1. Quyết định đã chốt

| Hạng mục | Quyết định |
|---|---|
| Ngôn ngữ | **Rust** (engine, daemon, CLI, protocol). JS engine: **V8** nhúng qua `deno_core`/`v8` crate. Không viết C++/Zig của riêng |
| Engine | **Engine riêng** dựng trên các crate có thực chiến: `html5ever` → DOM riêng → `cssparser`+`selectors`+`stylo` → `taffy` + `parley` (HarfRust) → **không paint** ở chế độ agent (tiny-skia chỉ để render/chụp ảnh) → `accesskit` → `hyper`/`reqwest`+`rustls` |
| Giao diện cho agent | **Native protocol 5 động từ** (`snapshot`, `act`, `wait`, `observe`, `read`) + **CLI** + **MCP adapter 4–6 tool**; **CDP chỉ là endpoint tương thích** cho Playwright/Puppeteer |
| Người xem | **App desktop Linux có cửa sổ riêng** (`zotaka-app`, Rust GUI toolkit đang được nghiên cứu chọn ở `docs/research/05-linux-gui-shell.md`): cửa sổ xem trang + timeline agent click/nhập gì + highlight phần tử + takeover; chỉ bật render khi người xem. `zotaka watch` chỉ còn là alias mở app. |
| Tương thích | "Đủ tốt cho đa số trang phổ biến": JS thật, login, SPA React/Vue; **loại trừ có tuyên bố**: WebGL/Canvas nặng, service worker, anti-bot (Cloudflare) ở giai đoạn đầu |
| Đường lùi | `PageBackend` trait: engine riêng (mặc định) + `chrome-headless-shell` opt-in cho trang fail (rõ nhãn, không bật mặc định vì ~184 MB PSS) |
| License | **Apache-2.0 hoặc MIT** (đối thủ chính Lightpanda là AGPL) |
| Phạm vi OS | **Chỉ Linux** (x64 + arm64), Wayland + X11; bỏ Windows/macOS khỏi kế hoạch |

## 2. Kiến trúc

```
zotaka (CLI)  /  MCP adapter  /  zotaka-app (cửa sổ desktop)   ← người dùng & agent
        │  JSON 5-verb protocol (stdio / WebSocket)
        ▼
zotakad (daemon, ngoài sandbox)
  - nhận lệnh, phân bổ session, quota, warm pool
  - network broker: cookie jar theo session, TLS/HTTP2, HTTP cache dùng chung
  - spawn/giám sát worker; chết → session lỗi thường, retry được
        │  postcard (control) + memfd/zerocopy (payload lớn)
        ▼
worker = 1 session = 1 thread = 1 V8 isolate (sandbox: namespaces + Landlock + seccomp-bpf)
  - DOM arena theo page (reset khi navigation)
  - Stylo (cascade) + Taffy/Parley (layout) — bắt buộc
  - V8 + startup snapshot; watchdog TerminateExecution + heap cap
  - KHÔNG paint; render theo yêu cầu (watch/screenshot/text)
```

- 1 session/process (không phải 1 tab/process): thắng về bộ nhớ, cô lập crash theo session.
- Giữ 1–2 worker đã khởi tạo sẵn (warm spare) → đường nhanh là attach + navigate.
- Cookie jar/storage thuộc **session**, mặc định incognito; không bao giờ đụng profile browser thật.
- Bounded queue ở mọi pipe (channels unbounded là bẫy tăng bộ nhớ).

## 3. Ngân sách hiệu năng (để được phép nói "nhanh nhất / nhẹ nhất")

| Chỉ số | Mốc phải đạt | Đối thủ/baseline |
|---|---|---|
| Cold start trang tĩnh (spawn → snapshot) | p50 ≤ 20 ms, p95 ≤ 50 ms | chrome-headless-shell 77–274 ms, Obscura 108 ms, Lightpanda ~295 ms (whole-process) |
| Cold start trang JS | p50 ≤ 100 ms | — |
| Warm click → DOM thấy dấu | p50 ≤ 10 ms | chưa engine nào công bố |
| PSS/session (idle) | p50 ≤ 20 MB, p95 ≤ 30 MB | Lightpanda 21–27 MB, Obscura 35 MB, chrome-headless-shell 184 MB |
| Sessions/GB | ≥ 32 | Lightpanda ~36/GB, Chrome ~5/GB |
| Binary | ≤ 30 MiB | Lightpanda 62 MiB, servo-fetch 72 MiB, headless-shell 150 MiB |
| Throughput tĩnh 8 vCPU (25 worker) | ≥ 200 trang/s | Lightpanda 194 trang/s (25 procs) |

Đo bằng **PSS** (`/proc/*/smaps_rollup` hoặc cgroup `memory.peak`), peak lấy mẫu ≤10 ms, cả cold lẫn warm page cache, cả loopback lẫn RTT chèn. Đo trên máy pinned, không đo trong CI dùng chung. Công bố raw JSON + spec máy + cả trục thua. Harness `bench/` viết trước, claim sau — bỏ Speedometer làm chỉ số chính (chỉ là cột phụ).

## 4. Ngân sách tương thích: cái gì là chặn cứng cho "trang phổ biến"

1. **Layout APIs** (`getBoundingClientRect`, `getComputedStyle`, `ResizeObserver`, `IntersectionObserver`, `rAF`) → không thể bỏ layout, chỉ bỏ được **paint**.
2. **Intl** → buộc JS engine phải có Intl đầy đủ → V8 (hoặc SpiderMonkey); QuickJS/Boa loại.
3. **ESM + import map, fetch/XHR, history/pushState, localStorage/cookies SameSite, form, Shadow DOM, MutationObserver, iframe**.
4. **CSP/COOP/CORS** + cookie/SameSite + **TLS/HTTP2 fingerprint giống Chrome** (bài học Ladybird: bị 403 tới khi chỉnh cipher/HTTP2) — cần cho login.
5. **Anti-bot** (Cloudflare challenge): Servo 0.9 vẫn fail; coi là ngoài cam kết giai đoạn đầu, có cảnh báo trong snapshot.
6. Service worker: bỏ, không nhắc tới.

## 5. Lộ trình

### Phase 0 — Spike + harness (2–4 tuần)
- Workspace Rust (`crates/`: `zotaka-protocol`, `zotaka-core`(DOM/loader), `zotaka-js`, `zotaka-layout`, `zotaka-daemon`, `zotaka-cli`), CI matrix Linux, `bench/` + fixture server.
- Đo baseline: chrome-headless-shell, Lightpanda (nếu cài được); đo V8 isolate + snapshot trong binary của ta (PSS) — con số duy nhất chưa ai công bố.
- Spike: `deno_core` snapshot + `html5ever` + `stylo` + `taffy` chạy trong 1 binary, 1 page tĩnh → `getBoundingClientRect` đúng.
- Chốt định nghĩa `time-to-first-actionable-snapshot`.

### Phase 1 — v0.1 headless agent browser (tháng 0–6)
- Object model: `App → Browser → Session(cookies/storage) → Page → Frame`.
- DOM + WebIDL bindings (surface lớn nhất phải tự viết), event loop, events.
- V8+snapshot, 1 isolate/trang, watchdog + heap cap.
- Layout Stylo+Taffy+Parley đủ cho rect/style/observers/rAF; ESM; fetch/XHR; history; storage; cookie(SameSite); form; MutationObserver; Shadow DOM cơ bản.
- Protocol 5 verb + CLI + MCP 4–6 tool; refs có generation, không tái sử dụng, lỗi typed; settle có `settled`/`pendingRequests`/`pageErrors`.
- `zotaka-app` (slice sớm): cửa sổ desktop — chọn session, xem trang (render bằng tiny-skia từ layout), timeline + highlight click/nhập; sau đó có live stream thấp fps + takeover.
- Daemon + worker/session + warm pool + seccomp-bpf/Landlock/namespaces. Mốc chấp nhận: login SSR/MPA + SPA React/Vue đơn giản; đạt ngân sách mục 3 trên fixture; 100 session soak không leak.
- Không có: paint đầy đủ, iframe, worker, WebGL.

### Phase 2 — v0.5 (tháng 6–18)
Paint path (tiny-skia → Vello/wgpu), CSS breadth (grid/flex edge, container queries, `:has()`), Shadow DOM/custom elements đầy đủ, iframe, workers, Canvas 2D, CSP/CORS, WebCrypto, HTTP cache, Chrome-parity TLS/HTTP2, xử lý anti-bot, CDP endpoint cho Playwright (breakout cho cộng đồng), crash containment process-per-site, đóng gói `.deb` + AppImage (+ AUR/Flatpak) bằng `cargo-packager`.

### Phase 3 — v1.0 (năm 1–3)
SPA phổ biến đầy đủ: routing phức tạp, CSS phức tạp, WebGL, WASM, virtual list, editor. Số liệu công khai: task-success trên WebVoyager/WebBench/BU Bench tại 1/25/100 session + WPT trend + leak sau 1000 session.

## 6. Chiến lược "ít lỗi"

1. Ranh giới process sandbox theo session → bug renderer = mất 1 session, không mất daemon.
2. WPT chạy mỗi commit, dashboard diff; báo cáo cả trục fail.
3. Differential test: cùng URL → so text DOM/a11y tree/box với Chromium pinned.
4. `cargo-fuzz` mọi decoder (CSS, protocol, image), `proptest` round-trip serialize.
5. `rr` cho bug chập chờn; soak 1000 session; cgroup `memory.max`/`pids.max`, OOM-kill (137) là trạng thái thường có retry.
6. Lỗi typed qua IPC (`enum`, không panic vì input attacker-controlled).
7. Deadline per-navigation/per-script; `TerminateExecution` là bẫy cuối.

## 7. Rủi ro đã biết (nói thẳng với người dùng)

- **Engine riêng rất đắt**: Lightpanda (Zig+V8, bỏ paint) mất 3 năm 10k commit mới ~89% WPT (12/2026); Blitz (Rust, không JS) 2.4 năm mới 11% WPT; Servo 14 năm 76.7% WPT. Với 1–5 người: 6 tháng được agent browser cho SSR/login/simple SPA; **1–3 năm** mới "đa số trang phổ biến"; không có con số Chrome-parity nhanh.
- V8 packaging Linux + custom snapshot chưa đo → 1 eng-week spike.
- Anti-bot/Cloudflare có thể khiến "login flow" thất bại ngoài HN/facebook/Google (cần lab riêng).
- "Nhanh nhất/nhẹ nhất" chỉ đúng trên workload agent (không pixel), 20 ms là mục tiêu đề ra (không phải gì ai cũng đã làm được) — sẽ công bố dạng câu có điều kiện, có harness mở.
- Top-N site list chưa có: cần chốt 20–50 site + login flow làm danh sách đo hàng tháng.

## 8. Việc làm ngay khi bắt đầu code

1. `zotaka-protocol` viết chung 5 verb + schema (chốt contract trước).
2. `bench/` harness + baseline Chrome/Lightpanda (Linux).
3. Spike V8+snapshot+stylo+taffy+html5ever 1 binary.
4. Chốt GUI toolkit cho `zotaka-app` (xem `docs/research/05-linux-gui-shell.md`) rồi làm slice cửa sổ desktop.
5. Sau đó mới tới DOM/WebIDL, loader, layout glue, daemon, CLI.

## 9. Người dùng Linux nhận được gì (sản phẩm)

Chỉ build cho Linux:

| Thứ người dùng cài | Dạng | Khi nào |
|---|---|---|
| **App cửa sổ riêng** (`zotaka-app`) | Cửa sổ desktop Linux, icon trong menu ứng dụng: xem session, xem trang, timeline agent click/nhập gì, highlight phần tử, takeover | Slice đầu (tuần 4–8) bản tối giản → hoàn thiện dần |
| `zotaka` (CLI) + `zotakad` (daemon) | 1 binary tĩnh, không phụ thuộc runtime ngoài (không cần Electron/WebView/Chromium/GTK) | Phase 0 → Phase 1 |
| Bản đóng gói | tarball tĩnh → `.deb` (cargo-packager) → AppImage → AUR/Flatpak sau | `.deb`/AppImage từ Phase 1 |

Chỉ Linux: không có MSI/dmg/notarize/winget; không runtime phụ thuộc kiểu WebView2. Bản cài đầy đủ (app + daemon) mục tiêu ≤ 30 MiB.

## 10. `zotaka-app` — cửa sổ desktop Linux (đã chốt toolkit)

- **Toolkit: egui/eframe 0.38 (backend `wgpu`)** — `docs/research/05-linux-gui-shell.md`.
  Chọn vì: Wayland + X11 native, thuần Rust, không GTK/WebKit, có AccessKit, IME/font hệ thống (CJK), stream texture RGBA đơn giản, và đường sau lên Vello/wgpu để vẽ trang trực tiếp.
  Số đo: binary ~15.2 MiB (bản `glow`, stripped), PSS idle 88.5 MiB dưới X11+llvmpipe; bản `wgpu` chưa đo (phải đo trước khi chốt `wgpu` vs `glow`).
- **Dự phòng: GTK4 4.24 + libadwaita** (đẹp/như native nhất, CJK/AT-SPI tốt nhất, nhưng ~203.7 MiB PSS và kéo theo bộ C runtime).
- **Kiến trúc app**: client mỏng, không chứa DOM/JS. Nói cùng protocol với `zotakad` qua Unix socket trong `$XDG_RUNTIME_DIR/zotaka`.
  * Viewport: 1 `TextureHandle` tái sử dụng, cập nhật `set(ColorImage)`; slot "latest-frame-wins" sức chứa 1 (không hàng đợi); frame RGBA 1280×800 = 4.1 MB, 10 fps ≈ 41 MB/s; 640×360 = 0.9 MB.
  * Giao diện: chọn session, URL bar, viewport trang, timeline hành động (click/type/navigate/error), highlight phần tử; takeover bật/tắt rõ ràng (map toạ độ qua letterbox).
  * Render trang phía engine bằng tiny-skia (CPU) cho snapshot/screenshot/live; GPU/Vello để sau.
- **Gotcha phải nhớ**: đặt `app_id` trùng tên file `.desktop`; Wayland cấm đặt vị trí cửa sổ → không lưu x/y; không có renderer CPU thuần → cần Mesa llvmpipe/lavapipe khi máy không GPU; Flatpak cần `--socket=wayland --socket=fallback-x11 --share=ipc --device=dri` + `--filesystem=xdg-run/zotaka` và không spawn được engine host từ trong sandbox; tray dùng `ksni` (không kéo GTK); hộp thoại dùng `rfd` (portal) hoặc modal ngay trong app.
- **Phụ thuộc hệ thống**: `libwayland-client0`, `libxkbcommon0`, (X11) `libx11-6`, `libxkbcommon-x11-0`, `libxcursor1`, `libxrandr2`, `libxi6`, (wgpu) `libvulkan1` + Mesa ICD; `fonts-noto-cjk` chỉ là Recommends.

### Mốc "mở được cửa sổ" (slice sớm)
1. **Tuần 4–8**: `zotaka-app` mở được từ menu ứng dụng; hiện session + timeline + viewport render 1 trang tĩnh bằng ảnh từ engine (tiny-skia), highlight chỗ agent click/gõ.
2. **Tháng 3–6**: streaming frame 5–10 fps khi đang xem, takeover chuột/phím, nhiều session, `.deb` + AppImage.
