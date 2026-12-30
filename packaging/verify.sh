#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${ZOTAKA_VERSION:-$(awk -F'"' '/^version = /{print $2; exit}' "$ROOT/Cargo.toml")}"
DIST_DIR="${DIST_DIR:-$ROOT/.dist}"
MACHINE="$(uname -m)"
case "$MACHINE" in
    x86_64) DEB_ARCH=amd64; APPIMAGE_ARCH=x86_64 ;;
    aarch64 | arm64) DEB_ARCH=arm64; APPIMAGE_ARCH=aarch64 ;;
    *) echo "unsupported architecture: $MACHINE" >&2; exit 1 ;;
esac

TARBALL="$DIST_DIR/zotaka-${VERSION}-${MACHINE}.tar.gz"
DEB="$DIST_DIR/zotaka-browse_${VERSION}_${DEB_ARCH}.deb"
APPIMAGE="$DIST_DIR/zotaka-${VERSION}-${APPIMAGE_ARCH}.AppImage"
DESKTOP="$ROOT/packaging/zotaka-app.desktop"
BINARIES=(zotakad zotaka-worker zotaka zotaka-app zotaka-mcp)
SIZES=(32 48 64 128 256)
BUDGET_KIB=30720

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

for artifact in "$TARBALL" "$DEB" "$APPIMAGE"; do
    [[ -f "$artifact" ]] || fail "missing artifact $artifact"
done

command -v desktop-file-validate >/dev/null 2>&1 || fail "desktop-file-validate not found"
desktop-file-validate "$DESKTOP"
[[ "$(basename "$DESKTOP")" == "zotaka-app.desktop" ]] || fail "desktop basename must be zotaka-app.desktop"
for field in "Type=Application" "Exec=zotaka-app" "Icon=zotaka-app" "StartupWMClass=zotaka-app" "Terminal=false"; do
    grep -qxF "$field" "$DESKTOP" || fail "desktop entry missing $field"
done

TAR_LIST="$(tar -tzf "$TARBALL")"
for bin in "${BINARIES[@]}"; do
    grep -qxF "bin/$bin" <<< "$TAR_LIST" || fail "tarball missing bin/$bin"
done
grep -qxF "share/applications/zotaka-app.desktop" <<< "$TAR_LIST" || fail "tarball missing desktop entry"
grep -qxF "share/icons/hicolor/scalable/apps/zotaka-app.svg" <<< "$TAR_LIST" || fail "tarball missing scalable icon"
for size in "${SIZES[@]}"; do
    grep -qxF "share/icons/hicolor/${size}x${size}/apps/zotaka-app.png" <<< "$TAR_LIST" ||
        fail "tarball missing ${size}px icon"
done
echo "ok tarball $(stat -c %s "$TARBALL") bytes"

[[ "$(dpkg-deb --field "$DEB" Package)" == "zotaka-browse" ]] || fail "deb Package field"
[[ "$(dpkg-deb --field "$DEB" Version)" == "$VERSION" ]] || fail "deb Version field"
[[ "$(dpkg-deb --field "$DEB" Architecture)" == "$DEB_ARCH" ]] || fail "deb Architecture field"
depends="$(dpkg-deb --field "$DEB" Depends)"
recommends="$(dpkg-deb --field "$DEB" Recommends)"
for dep in libc6 libgcc-s1 libwayland-client0 libxkbcommon0 libx11-6 libxkbcommon-x11-0 \
    libxcursor1 libxrandr2 libxi6 libvulkan1 mesa-vulkan-drivers; do
    tr ',' '\n' <<< "$depends" | sed 's/^ *//' | grep -qE "^$dep( |\$)" ||
        fail "deb Depends missing $dep"
done
grep -q "^fonts-noto-cjk" <<< "$recommends" || fail "deb Recommends missing fonts-noto-cjk"
if grep -qiE 'gtk|webkit|electron|chromium' <<< "$depends" || grep -qiE 'gtk|webkit|electron|chromium' <<< "$recommends"; then
    fail "deb dependencies mention GTK, WebKit, Electron, or Chromium"
fi
DEB_CONTENTS="$(dpkg-deb -c "$DEB")"
for bin in "${BINARIES[@]}"; do
    grep -qF "./usr/bin/$bin" <<< "$DEB_CONTENTS" || fail "deb missing /usr/bin/$bin"
done
grep -qF "./usr/share/applications/zotaka-app.desktop" <<< "$DEB_CONTENTS" || fail "deb missing desktop entry"
for size in "${SIZES[@]}"; do
    grep -qF "./usr/share/icons/hicolor/${size}x${size}/apps/zotaka-app.png" <<< "$DEB_CONTENTS" ||
        fail "deb missing ${size}px icon"
done
installed_kib="$(dpkg-deb --field "$DEB" Installed-Size)"
echo "ok deb file $(stat -c %s "$DEB") bytes installed ${installed_kib} KiB budget ${BUDGET_KIB} KiB"
if (( installed_kib > BUDGET_KIB )); then
    echo "over-budget installed size: ${installed_kib} KiB > ${BUDGET_KIB} KiB"
fi

verify_tmp="$(mktemp -d "${TMPDIR:-/tmp}/zotaka-verify.XXXXXX")"
trap 'rm -rf "$verify_tmp"' EXIT
dpkg-deb -x "$DEB" "$verify_tmp/deb"
desktop-file-validate "$verify_tmp/deb/usr/share/applications/zotaka-app.desktop"
du -sk "$verify_tmp/deb" | awk '{print "deb-extracted " $1 " KiB"}'

offset="$("$APPIMAGE" --appimage-offset)"
[[ "$offset" =~ ^[0-9]+$ ]] || fail "cannot read AppImage offset"
if command -v unsquashfs >/dev/null 2>&1; then
    unsquashfs -o "$offset" -ll "$APPIMAGE" > "$verify_tmp/appimage-list.txt"
    for bin in "${BINARIES[@]}"; do
        grep -qE " squashfs-root/usr/bin/$bin\$" "$verify_tmp/appimage-list.txt" ||
            fail "AppImage missing usr/bin/$bin"
    done
    grep -qE '^-rwx.* squashfs-root/AppRun$' "$verify_tmp/appimage-list.txt" ||
        fail "AppImage missing executable AppRun"
    grep -qE ' squashfs-root/zotaka-app\.desktop$' "$verify_tmp/appimage-list.txt" ||
        fail "AppImage missing root desktop entry"
    grep -qE ' squashfs-root/zotaka-app\.png$' "$verify_tmp/appimage-list.txt" ||
        fail "AppImage missing root icon"
    grep -qE ' squashfs-root/\.DirIcon -> zotaka-app\.png$' "$verify_tmp/appimage-list.txt" ||
        fail "AppImage missing .DirIcon"
    unsquashfs -o "$offset" -cat "$APPIMAGE" zotaka-app.desktop > "$verify_tmp/zotaka-app.desktop"
    desktop-file-validate "$verify_tmp/zotaka-app.desktop"
fi
echo "ok appimage $(stat -c %s "$APPIMAGE") bytes"
