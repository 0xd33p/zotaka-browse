# 05 — Linux GUI shell toolkit for `zotaka-app`

Researched 2026-12-30. Scope: the Linux-only native desktop shell that opens from the app menu, shows engine frames (RGBA/PNG at 5–10 fps), renders the action timeline/sessions/URL bar, accepts human takeover input, and may later draw pages with wgpu/Vello. No Chromium/WebKit. Claims are sourced; **Unknowns** lists what was not verified.

## Recommendation

**Use egui/eframe 0.38.1 (wgpu backend) for `zotaka-app`.** Of the candidates, egui is the best fit: native Wayland + X11, a Rust-native stack with no GTK/WebKit runtime dependency, AccessKit, working IME/system-font fallback (including recent CJK fixes), simple RGBA texture streaming, and a direct path to wgpu/Vello custom rendering later. The measured cost is an **88.5 MiB PSS** idle process under X11/llvmpipe with a **15.2 MiB** stripped binary using the smaller `glow` backend; the default `wgpu` build will be larger (size not yet measured) [B1][B2][E1].

**Runner-up: GTK4 4.24 + libadwaita 1.10 via gtk4-rs 0.11.5.** Pick it if native Linux look, best-in-class Pango/HarfBuzz CJK, IME, AT-SPI accessibility and Flatpak integration outweigh a ~2.3× higher idle PSS (203.7 MiB under llvmpipe) and a large C runtime shared with the GNOME stack [B2][T1]. **Slint 1.19** is the low-memory alternative (17.35 MiB PSS, 19.6 MiB binary, software renderer) but is not the runner-up because its low-memory software renderer documents text support as “western scripts” only, and its license requires attribution [S1][S2][B2].

## Comparison — capability and fit

| Candidate (current version, date) | License | Linux windowing / scaling | Software / no-GPU | Frame streaming, input, text |
|---|---|---|---|---|
| **egui/eframe 0.38.1** (2026-12-15) [C] | MIT OR Apache-2.0 [E1] | winit 0.30.13; Wayland + X11 enabled by default; scaling comes from winit into egui; fractional 125–150% behaviour is **not validated here** [E1][W1] | wgpu 30 (Vulkan/GL) is default since 0.34; `glow` (OpenGL) optional; no CPU-only renderer — relies on llvmpipe/lavapipe [E1][B2] | `ColorImage` RGBA → `TextureHandle::set`; pointer/keyboard/IME/clipboard; AccessKit default; `system_fonts` default since 0.37, CJK punctuation/full-width fixes in 0.38; no bidi/RTL [E1][E2][E3][B1] |
| **Slint 1.19.1** (2026-11-24) [C] | GPL-3.0-only OR Royalty-free-2.0 OR commercial; free desktop use requires `AboutSlint` or public badge [S2][S3] | winit backend supports X11 + Wayland (separate features); Qt optional; LinuxKMS; scale-factor API exists [S1] | Real `renderer-software` (CPU, partial/line-by-line) and CPU-only Skia; software renderer: no rotation/scaling, **“text rendering currently limited to western scripts”** [S1] | `Image::from_rgba8(SharedPixelBuffer)` (new immutable image per frame); `TouchArea`/`FocusScope`; input methods marked supported in benchmark; AccessKit default; built-in tray via `ksni` [S1][S4][B1] |
| **iced 0.14.0** (2025-12-07) [I1] | MIT [C] | winit fork + wgpu 27; `x11`/`wayland` feature flags added in 0.14 [I1] | `iced_tiny_skia` + `softbuffer` CPU fallback; no benchmark numbers [I2] | Image handles + concurrent decode/upload; full input/IME; cosmic-text 0.15; **no AccessKit in 0.14** (issue #552 still open) [I1][I3] |
| **GPUI 0.3.0** (2026-12-09) [C] | Apache-2.0; pre-1.0, breaking changes, no MSRV promise [G1][G2] | `gpui_platform` `wayland` + `x11` (not default); picks Wayland when `WAYLAND_DISPLAY` is set, **no fallback** if unreachable; fractional scaling needs extra protocols [G3] | wgpu on Linux, Vulkan/OpenGL adapter; benchmark ran on Vulkan llvmpipe; no dedicated CPU renderer [G2][B2] | `RenderImage` from bytes; **no in-place texture update** (issue #833, 2026-12-18) → allocate/upload/destroy churn per frame; IME + AccessKit; needs fontconfig [G3][G4] |
| **GTK4 4.24.0** (2026-09-11) + **libadwaita 1.10.0** (2026-09-14); gtk4 0.11.5 [T1][T2] | LGPL-2.1-or-later (GTK/libadwaita); gtk-rs MIT [T3] | GDK Wayland + X11; 4.24 adds fractional-scale pixel snapping and other 4.22/4.24 scaling fixes [T1][T4] | GSK Vulkan/GL; Cairo CPU fallback; benchmark observed GL renderer at 203.7 PSS; forcing Cairo in an earlier test cut GTK to ~68 PSS [B1][B2] | `GdkTexture`/`GtkPicture`; best CJK + IME (Pango/HarfBuzz); native AT-SPI accessibility; portals built in [T3][F2] |
| **Dioxus 0.7 native / Blitz** (Dioxus 0.7.10, 2026-11-27; 0.8.0-alpha.4) [C] | MIT OR Apache-2.0 [D1] | Blitz + winit; both Wayland/X11 expected, **not benchmarked** [D2] | WGPU/Vello; Blitz experimented with Vello CPU; maturity low, not validated for our path [D2] | HTML/CSS UI rendered natively; AccessKit optional; official docs call native renderer experimental; Blitz is “work in progress… not focused on performance” [D1][D2] |
| **wry 0.58.2 + tao 0.38.0** (2026-11) [C] | Apache-2.0 OR MIT [W2] | Linux WebKitGTK 4.1 over GTK3; Wayland needs the `build_gtk` path [W2] | WebKitGTK via llvmpipe; heavy [B2] | Reintroduces WebKit and a second web engine; Tauri fixture 340.5 MiB PSS; violates the no-WebKit constraint — reject [B2][W2] |
| **xilem/Masonry 0.5.0** (2026-12-03) [X1] | Apache-2.0 [X1] | winit; Wayland/X11; needs Vulkan loader; fractional scaling unverified [X1] | Vello/wgpu, GPU required; Vello CPU is used only by the testing harness in 0.5 [X1] | Widgets and AccessKit exist, but project is explicitly experimental; no benchmark; not shippable for this milestone [X1] |
| **vello 0.12.1 + winit 0.30.13 custom** (2026-12-07) [V1] | Apache-2.0 OR MIT [V1] | winit both | Vello GPU or `vello_cpu` (CPU renderer exists) [V1] | A renderer, not a toolkit: widgets, text editing, IME, a11y, dialogs, tray, focus all custom [V1] |

## Comparison — footprint, dependencies, packaging, momentum

| Candidate | Linux binary / idle PSS (Dec 2026 benchmark) | Runtime dependency surface | Packaging / desktop integration | 2026 momentum and main risk |
|---|---|---|---|---|
| egui/eframe | **15.2 MiB** exe (glow, stripped) / **88.5 MiB** PSS, llvmpipe [B2]; wgpu exe/PSS not measured | No GTK/WebKit; Wayland or X11 client libs, xkbcommon, Vulkan loader or EGL/GL + Mesa driver; dialogs/tray are separate crates [E1][W1] | `.deb` + AppImage straightforward; Flatpak on freedesktop runtime; see IPC caveat below | Large: 14.9M recent crates.io downloads, 0.34–0.38 shipped Mar–Dec 2026 [C][E1]; risk is custom-drawn appearance and a long tail of Wayland edge cases |
| Slint | **19.6 MiB** exe / **17.35 MiB** PSS, winit software [B2] | winit; software path needs no GPU; Skia adds a heavy C++ build [S1] | Same as egui; package must satisfy attribution; Flatpak fine | 2.0M recent downloads, vendor-backed; risk = software CJK limitation, non-OSI attribution license, wgpu feature marked unstable, earlier benchmark prototype used patched Slint [B1][S1][S2] |
| iced | Not measured | No GTK; wgpu or tiny-skia/softbuffer [I2] | Same as egui; dialogs/tray third-party | 1.3M recent downloads; 0.14 has been current for 12 months; risk = accessibility absent, slower cadence, no data |
| GPUI | **28.2 MiB** bare / **42.4 MiB** with gpui-component; PSS **135.5 / 154.9 MiB** (Vulkan llvmpipe) [B2] | fontconfig, Wayland, xkbcommon, xcb, xkbcommon-x11, Vulkan loader [G3] | No official bundler/tray; API churn; pre-1.0 pinned releases advised [G1][G2] | 1.0M recent downloads; Zed/Delta backing; risk = 3-week-old standalone repo, breaking changes, no in-place frame texture (exactly our use case) [G4] |
| GTK4 + libadwaita | **0.5 MiB** exe + GTK runtime / **203.7 MiB** PSS, GL+llvmpipe [B2] | GTK4, libadwaita, GLib, GObject, Pango, HarfBuzz, Cairo, GdkPixbuf, Graphene, fontconfig, portal backend [T3] | Flatpak easiest (GNOME runtime includes toolkit); `.deb` needs a distro new enough; AppImage must bundle GTK stack — hard | 2.6M recent gtk4 downloads; mature and actively released; risk = memory, C runtime version coupling, direct wgpu embedding is awkward |
| Dioxus native/Blitz | Not measured | wgpu/Vello [D1] | `dx` bundling exists; Flatpak unverified | 1.9M recent Dioxus downloads across targets; native renderer is experimental; use only as a future experiment |
| wry/tao | **6.7 MiB** exe (Tauri fixture) + WebKitGTK / **340.5 MiB** PSS [B2] | WebKitGTK 4.1 + GTK3 + WebKit helper processes [W2] | Tauri bundler; Flatpak needs a WebKit-capable GNOME runtime | Mature, but adds the exact heavy engine dependency the project excludes |
| xilem / custom Vello | Not measured | xilem needs winit, Vulkan loader, clang; custom Vello needs winit plus text/widget code [X1][V1] | Manual; no turnkey shell | xilem ~5.9k recent downloads; both are high-effort/high-risk for a shell |

Benchmark notes: the 2026-12-08 series is an idle 960×640 fixture on Ubuntu 24.04 **X11/Xvfb with Mesa llvmpipe**, not a loaded video test; the egui variant used **glow** and older Slint was software-rendered [B1][B2]. A paired X11 vs Wayland (labwc) run showed egui PSS rising from 91.81 to 111.45 MiB while Slint was nearly flat (17.50 → 17.61) [B1]. Crates.io “recent” is the last 90 days, read 2026-12-30 [C].

## Why egui, and how the frame path should work

- **Raw frames are cheap at this rate.** 1280×800 RGBA is 4.1 MB; 10 fps is ~41 MB/s before copies; 640×360 is 0.9 MB. Uploading one reused texture per frame is trivial for any GPU backend; the cost to control is PNG decoding and copies, not the toolkit [E2].
- **Streaming pattern:** decode PNG on a worker (or make the engine send raw RGBA); publish into a bounded slot/channel; on the UI thread take only the newest frame; keep one `TextureHandle`, call `set(ColorImage)` on it, and request a repaint then — never allocate a new texture per frame. Implement latest-frame-wins with a capacity-1/“watch” slot, not a queue.
- **Input takeover:** allocate the page viewport as one egui `Response`; map pointer positions through the displayed image rectangle (letterbox-aware) to page coordinates; enable click/drag capture only while “human takeover” is active. Route keyboard input only when the viewport has focus, not while the URL bar is editing.
- **Future wgpu/Vello:** with the `wgpu` backend, `egui-wgpu` exposes the render state and custom paint callbacks; engine textures can be registered as native textures and a Vello pass can render offscreen into a wgpu texture shown in the viewport [E1]. This is why wgpu is the recommended default now; `glow` is the fallback if the measured wgpu binary is too large (eframe docs say glow “significantly” reduces binary size) [E1].
- **Text/IME:** enable `system_fonts` (default) and bundle/install Noto CJK; 0.38 fixed missing full-width/CJK punctuation glyphs, and 0.34/0.35 improved IME [E3]. egui still lacks bidi/RTL; not required for zh/ja/ko UI, but flag for Arabic/Hebrew.
- **Accessibility:** AccessKit is on by default; provide labels/roles for URL bar, buttons, session rows and timeline rows, and expose a text summary for the pixel viewport. Do not rely on AccessKit alone for keyboard operability (focus order, shortcuts).

## Minimal dependency set for the recommended shell

Rust crates (no GTK/WebKit):

```toml
eframe = { version = "0.38", default-features = false, features = [
  "wgpu", "wayland", "x11", "accesskit", "default_fonts", "system_fonts",
  "clipboard", "links", "persistence"
] }                                   # if size wins over wgpu path: replace "wgpu" with "glow"
image = { version = "0.25", default-features = false, features = ["png"] }  # only for PNG frames/icons
rfd = "0.18"                         # optional: default xdg-portal backend; in-app modals can replace it
ksni = { version = "0.4", default-features = false, features = ["blocking"] } # optional tray, no Tokio
```

System runtime (Debian/Ubuntu names; let `dpkg-shlibdeps` confirm the exact `.deb` set): `libwayland-client0`, `libxkbcommon0`; for X11 `libx11-6`, `libxkbcommon-x11-0`, `libxcursor1`, `libxrandr2`, `libxi6`; for wgpu `libvulkan1` plus Mesa/vendor ICD (llvmpipe/lavapipe for no GPU) or `libegl1`/`libgl1` if using glow; a CJK font such as `fonts-noto-cjk` as a Recommends, not a hard dependency. D-Bus/portal (`xdg-desktop-portal` + backend; `zenity` only if using rfd message dialogs) is needed only when dialogs are used [R1]. No GTK, no WebKitGTK.

## Packaging and platform gotchas

- **Wayland:** set a stable app_id on the window/viewport that matches the `.desktop` basename, otherwise the taskbar icon and app-menu association fail; Wayland forbids absolute window positioning, so do not persist window x/y. Test IME (CJK), clipboard, drag-and-drop and 125%/150% scaling on GNOME and KDE; the benchmark did not cover these [E1][W1][B1].
- **Software rendering:** “no GPU” still needs Mesa llvmpipe/lavapipe; eframe has no CPU rasterizer. Expect higher CPU at 10 fps than the idle figures, and measure loaded frames at 1280×800 on Xvfb/llvmpipe. GTK can cut memory with `GSK_RENDERER=cairo`, at a rendering-quality/performance tradeoff [B1].
- **Flatpak:** use the freedesktop runtime; `--socket=wayland --socket=fallback-x11 --share=ipc --device=dri`. Portals handle file open/save without extra permissions; same-dir storage and settings belong under XDG dirs [F1][F2]. A Flatpak cannot spawn a host `zotaka` engine binary: either run the engine inside the sandbox or expose a Unix socket under `$XDG_RUNTIME_DIR/zotaka` and add `--filesystem=xdg-run/zotaka`. A host TCP connection requires `--share=network` (broad). Avoid `--filesystem=home`; use the portal.
- **Accessibility in Flatpak:** D-Bus is filtered by default; an October 2026 app report fixed AT-SPI access by adding `--talk-name=org.a11y.Bus` [F1][F3]. Verify with Orca on a sandboxed build.
- **Tray:** not needed for MVP. If added, prefer `ksni` (StatusNotifierItem) so no GTK3/AppIndicator is pulled in; GNOME requires the AppIndicator extension. `tray-icon` defaults to libappindicator/GTK3; use its `ksni` feature if chosen [K1]. Flatpak tray permissions were not verified.
- **Dialogs:** `rfd` defaults to the XDG portal (needs `libdbus` and a file-chooser portal; zenity for message dialogs) [R1]. For confirmations/errors, use in-app egui modals; reserve rfd for open/save/export.
- **`.deb` / AppImage:** both are easy; AppImage should bundle only the app and icon/desktop file, rely on host Mesa/Vulkan, and be tested on the oldest glibc target. `cargo-packager` 0.11.8 is still the latest release (2025-11-27) — check maintenance before making it the only packaging path [P1].
- **GTK runner-up:** use Flatpak (GNOME runtime) first; `.deb` on Ubuntu 24.04 gets GTK 4.14/libadwaita 1.5, not 4.24/1.10 [B2]. GTK gets portals and native file/save dialogs for free, but AppImage is significantly harder.
- **Rejected:** `wry/tao` + WebKitGTK adds a full WebKit engine and helper processes (Tauri 340.5 MiB PSS) and is unnecessary when frames already come from our engine [W2][B2]. Dioxus native, xilem and custom Vello are too immature (or too much work) for this shell; revisit Blitz only as an experiment for direct HTML rendering, not as the chrome toolkit [D1][X1].

## Unknowns (must measure before committing)

1. **wgpu eframe**: binary size and PSS under llvmpipe/lavapipe; benchmark used glow. Also test wgpu GLES vs Vulkan adapter selection on old Intel/AMD and in Flatpak.
2. **Loaded frame path**: CPU, GPU upload latency and memory at 10 fps, 1280×800, both RGBA and PNG, on a real GPU and on llvmpipe. All benchmark numbers are idle.
3. **Wayland**: egui fractional scaling (125%/150%), IME/CJK into page fields, clipboard, drag-and-drop, and multi-monitor scale changes on GNOME 50/KDE Plasma; not in the X11 benchmark.
4. **Slint CJK**: whether `software-renderer-systemfonts` or the Skia/FemtoVG renderers remove the documented “western scripts” limitation; if not, Slint software is disqualified for a multilingual browser UI.
5. **GPUI**: whether in-place texture replacement (#833) lands; until then 5–10 fps frame updates cause texture churn.
6. **Flatpak specifics**: exact accessibility metadata in current Flatpak, tray/SNI permission, and whether the engine socket path/`--filesystem=xdg-run/zotaka` works across engines launched outside the app; nested sandboxing if the engine is bundled.
7. **rfd/Zenity** availability inside the freedesktop runtime; avoid depending on zenity for message dialogs.
8. **Dioxus native / Blitz** performance, Linux Wayland behavior and packaging maturity are unmeasured; no benchmark exists.

## Sources

- [E1] eframe 0.38.1 docs and features (wgpu default, wayland/x11, AccessKit, system_fonts, glow size note): https://docs.rs/eframe/0.38.1/eframe/ ; eframe changelog (0.38.1 2026-12-14; 0.34 wgpu default, 2026-03-26; 0.37 system_fonts, 2026-10-15): https://github.com/emilk/egui/blob/master/crates/eframe/CHANGELOG.md ; releases (0.38.0 2026-12-01, 0.38.1 2026-12-15): https://github.com/emilk/egui/releases
- [E2] egui `ColorImage` and texture docs (0.38.1): https://docs.rs/egui/0.38.1/egui/struct.ColorImage.html ; https://docs.rs/egui/0.38.1/egui/struct.TextureHandle.html
- [E3] egui 0.38 release notes (CJK punctuation fixes, EmbeddedView; vello_cpu mention): https://github.com/emilk/egui/releases/tag/0.38.0 (2026-12-01)
- [S1] Slint cargo features (backends/renderers, accessibility, system-tray; software renderer limits): https://docs.slint.dev/latest/docs/rust/slint/docs/cargo_features/ ; backends and renderers: https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/ (accessed 2026-12-30)
- [S2] Slint Royalty-free Desktop, Mobile and Web Applications License 2.0 (attribution; no embedded): https://slint.dev/legal/royalty-free/2.0/ (accessed 2026-12-30)
- [S3] Slint 1.19 release blog (2026-11-16): https://slint.dev/blog/slint-1.19-released ; pricing: https://slint.dev/pricing/
- [S4] Slint `Image::from_rgba8` API: https://docs.rs/slint/latest/slint/struct.Image.html
- [I1] iced 0.14.0 release notes (2025-12-07): https://github.com/iced-rs/iced/releases/tag/0.14.0
- [I2] iced_tiny_skia 0.14.1 (software renderer description): https://lib.rs/crates/iced_tiny_skia
- [I3] iced accessibility issue #552 (open; last activity Dec 2025): https://github.com/iced-rs/iced/issues/552
- [G1] Zed blog, “GPUI Has Its Own Repository” (2026-12-09): https://zed.dev/blog/gpui-own-repository
- [G2] GPUI README / crate 0.3.0 (pre-1.0, Apache-2.0, wgpu on Linux): https://github.com/zed-industries/gpui ; https://docs.rs/gpui/0.3.0/gpui/
- [G3] GPUI Linux/FreeBSD platform docs (features, backend selection, system deps, fractional scaling note): https://gpui.rs/docs/platforms/linux/ (accessed 2026-12-30)
- [G4] GPUI issue #833, “In-place texture update API for dynamic RenderImage” (opened 2026-12-18): https://github.com/zed-industries/gpui/issues/833
- [T1] GTK 4.24.0 release news (2026-09-11): https://download.gnome.org/sources/gtk/4.24/gtk-4.24.0.news ; Phoronix release coverage (2026-09-12): https://www.phoronix.com/news/GTK-4.24-Released
- [T2] libadwaita 1.10.0 (2026-09-14): https://download.gnome.org/sources/libadwaita/1.10/ ; gtk4 crate 0.11.5 (2026-09-20) and libadwaita 0.9.2 (2026-07-07): https://crates.io/crates/gtk4
- [T3] GTK architecture overview (GDK, GSK, GLib, Pango, HarfBuzz): https://www.gtk.org/docs/architecture/ ; GTK 4 accessibility: https://docs.gtk.org/gtk4/section-accessibility.html
- [T4] GTK blog, “Snapping” (2026-05-28; fractional scaling pixel alignment): https://blogs.gnome.org/gtk/2026/05/28/snapping/
- [D1] Dioxus 0.7 release blog (2025-09-08; native renderer/Blitz, AccessKit; “work in progress… not focused on performance”): https://dioxuslabs.com/blog/release-070/
- [D2] Dioxus project structure docs (native renderer experimental): https://dioxuslabs.com/learn/0.7/beyond/project_structure/ ; Blitz roadmap/status: https://blitz.is/roadmap and https://github.com/DioxusLabs/blitz
- [W1] winit 0.30.13 docs and changelog (released 2026-12-08): https://docs.rs/winit/0.30.13/winit/changelog/v0_30/index.html
- [W2] wry README (Linux requires WebKitGTK 4.1 over GTK; `build_gtk` for Wayland): https://github.com/tauri-apps/wry (accessed 2026-12-30); WebKitGTK deps: https://v2.tauri.app/reference/webview-versions/
- [X1] Xilem README and 0.5.0 release notes (2026-12-03; experimental; GPU stack): https://github.com/linebender/xilem ; https://github.com/linebender/xilem/releases/tag/v0.5.0
- [V1] vello 0.12.1 (2026-12-07; vello_cpu and Vello GPU): https://crates.io/crates/vello ; https://github.com/linebender/vello
- [B1] “Rust desktop GUI comparison” README (features matrix, X11/Wayland paired results, GTK renderer experiment): https://github.com/HeyVasily/rust-desktop-comparison (desktop series 2026-12-08; accessed 2026-12-30)
- [B2] Same benchmark, desktop results and summary CSV (PSS, executable bytes, renderer, X11/llvmpipe): https://github.com/HeyVasily/rust-desktop-comparison/blob/main/docs/desktop-results.md ; https://github.com/HeyVasily/rust-desktop-comparison/blob/main/measurements/desktop-integrated-2026-12-08/summary.csv
- [F1] Flatpak sandbox permissions (`--device=dri`, Wayland/X11 sockets, network, portals, a11y note): https://docs.flatpak.org/en/latest/sandbox-permissions.html (accessed 2026-12-30)
- [F2] Flatpak portal support in GTK (file chooser, URI, notifications): https://docs.flatpak.org/en/latest/portals.html (accessed 2026-12-30)
- [F3] Flatpak AT-SPI report, PdfCraft issue #4612 (2026-10-25; fixed by `--talk-name=org.a11y.Bus` in #4641): https://github.com/storytold/pdfcraft/issues/4612
- [R1] rfd 0.18.0 docs (release 2026-11-07; XDG portal default, GTK optional, zenity note): https://docs.rs/rfd/0.18.0/rfd/
- [K1] ksni 0.4.0 docs (release 2026-12-24): https://docs.rs/ksni/0.4.0/ksni/ ; tray-icon README (libappindicator default vs ksni feature): https://github.com/tauri-apps/tray-icon
- [P1] cargo-packager crate (latest 0.11.8, 2025-11-27): https://crates.io/crates/cargo-packager
- [C] crates.io metadata for versions/dates/licenses/downloads, read 2026-12-30 via https://crates.io/api/v1/crates/{egui,eframe,slint,iced,gpui,gtk4,libadwaita,dioxus,wry,tao,xilem,vello,winit,rfd,ksni,tray-icon}
