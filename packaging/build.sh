#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${ZOTAKA_VERSION:-$(awk -F'"' '/^version = /{print $2; exit}' Cargo.toml)}"
PROFILE="${ZOTAKA_PROFILE:-dist}"
DIST_DIR="${DIST_DIR:-$ROOT/.dist}"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
BIN_DIR="$TARGET_DIR/$PROFILE"
TOOLS_DIR="$DIST_DIR/tools"
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1767225600}"

MACHINE="$(uname -m)"
case "$MACHINE" in
    x86_64)
        DEB_ARCH=amd64
        APPIMAGE_ARCH=x86_64
        APPIMAGETOOL_URL="https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage"
        APPIMAGETOOL_SHA256="ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0"
        RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64"
        RUNTIME_SHA256="2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d"
        ;;
    aarch64 | arm64)
        DEB_ARCH=arm64
        APPIMAGE_ARCH=aarch64
        APPIMAGETOOL_URL="https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-aarch64.AppImage"
        APPIMAGETOOL_SHA256="f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158"
        RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-aarch64"
        RUNTIME_SHA256="00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444"
        ;;
    *)
        echo "unsupported architecture: $MACHINE" >&2
        exit 1
        ;;
esac

BINARIES=(zotakad zotaka-worker zotaka zotaka-app zotaka-mcp)
TARBALL="$DIST_DIR/zotaka-${VERSION}-${MACHINE}.tar.gz"
DEB="$DIST_DIR/zotaka-browse_${VERSION}_${DEB_ARCH}.deb"
APPIMAGE="$DIST_DIR/zotaka-${VERSION}-${APPIMAGE_ARCH}.AppImage"

fetch_verified() {
    local url="$1" path="$2" sum="$3"
    mkdir -p "$(dirname "$path")"
    if [[ -f "$path" ]] && printf '%s  %s\n' "$sum" "$path" | sha256sum -c --status; then
        return
    fi
    curl -fsSL -o "$path" "$url"
    printf '%s  %s\n' "$sum" "$path" | sha256sum -c --status
}

stage_binaries() {
    local root="$1" bindir="$2"
    mkdir -p "$root/$bindir"
    for bin in "${BINARIES[@]}"; do
        install -m 0755 "$BIN_DIR/$bin" "$root/$bindir/$bin"
    done
}

install_assets() {
    local share="$1" size
    install -Dm644 packaging/zotaka-app.desktop "$share/applications/zotaka-app.desktop"
    install -Dm644 packaging/icons/hicolor/scalable/apps/zotaka-app.svg \
        "$share/icons/hicolor/scalable/apps/zotaka-app.svg"
    for size in 32 48 64 128 256; do
        install -Dm644 "packaging/icons/hicolor/${size}x${size}/apps/zotaka-app.png" \
            "$share/icons/hicolor/${size}x${size}/apps/zotaka-app.png"
    done
}

normalize() {
    find "$1" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +
}

if [[ "${ZOTAKA_SKIP_BUILD:-0}" != "1" ]]; then
    cargo build --workspace --profile "$PROFILE" --bins
fi
for bin in "${BINARIES[@]}"; do
    if [[ ! -x "$BIN_DIR/$bin" ]]; then
        echo "missing binary $BIN_DIR/$bin; build with cargo build --workspace --profile $PROFILE --bins" >&2
        exit 1
    fi
done

mkdir -p "$DIST_DIR"
rm -f "$DIST_DIR"/zotaka-*.tar.gz "$DIST_DIR"/zotaka-browse_*.deb "$DIST_DIR"/zotaka-*.AppImage

WORK="$(mktemp -d "${TMPDIR:-/tmp}/zotaka-package.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

stage_tar="$WORK/tarball"
stage_binaries "$stage_tar" bin
install_assets "$stage_tar/share"
normalize "$stage_tar"
tar --sort=name --format=gnu --owner=0 --group=0 --numeric-owner \
    -C "$stage_tar" -cf - bin share | gzip -9n > "$TARBALL"

deb_root="$WORK/deb"
stage_binaries "$deb_root" usr/bin
install_assets "$deb_root/usr/share"
install -Dm644 LICENSE "$deb_root/usr/share/doc/zotaka-browse/copyright"
install -Dm755 packaging/deb/refresh-metadata "$deb_root/DEBIAN/postinst"
install -Dm755 packaging/deb/refresh-metadata "$deb_root/DEBIAN/postrm"
installed_kib="$(du -sk --exclude=DEBIAN "$deb_root" | cut -f1)"
cat > "$deb_root/DEBIAN/control" <<EOF
Package: zotaka-browse
Version: $VERSION
Architecture: $DEB_ARCH
Maintainer: Zotaka Maintainers <maintainers@zotaka.invalid>
Installed-Size: $installed_kib
Depends: libc6 (>= 2.39), libgcc-s1, libwayland-client0, libxkbcommon0, libx11-6, libxkbcommon-x11-0, libxcursor1, libxrandr2, libxi6, libvulkan1, mesa-vulkan-drivers
Recommends: fonts-noto-cjk
Section: web
Priority: optional
Homepage: https://github.com/0xd33p/zotaka-browse
Description: Linux browser for AI agents with a native watch window
 Zotaka Browse is a Linux-only browser with its own Rust engine. An agent
 drives Sessions through a five-verb protocol from the zotaka CLI or the
 zotaka-mcp adapter, while a human watches in the zotaka-app window.
EOF
normalize "$deb_root"
dpkg-deb --root-owner-group --build "$deb_root" "$DEB" > /dev/null

appimagetool="${ZOTAKA_APPIMAGETOOL:-$TOOLS_DIR/appimagetool-$APPIMAGE_ARCH.AppImage}"
runtime="${ZOTAKA_APPIMAGE_RUNTIME:-$TOOLS_DIR/runtime-$APPIMAGE_ARCH}"
if [[ -z "${ZOTAKA_APPIMAGETOOL:-}" ]]; then
    fetch_verified "$APPIMAGETOOL_URL" "$appimagetool" "$APPIMAGETOOL_SHA256"
    chmod 0755 "$appimagetool"
fi
if [[ -z "${ZOTAKA_APPIMAGE_RUNTIME:-}" ]]; then
    fetch_verified "$RUNTIME_URL" "$runtime" "$RUNTIME_SHA256"
fi

appdir="$WORK/ZotakaAppDir"
stage_binaries "$appdir" usr/bin
install_assets "$appdir/usr/share"
install -Dm755 packaging/AppRun "$appdir/AppRun"
install -Dm644 packaging/zotaka-app.desktop "$appdir/zotaka-app.desktop"
install -Dm644 packaging/icons/hicolor/256x256/apps/zotaka-app.png "$appdir/zotaka-app.png"
ln -s zotaka-app.png "$appdir/.DirIcon"
ARCH="$APPIMAGE_ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$appimagetool" \
    --no-appstream --runtime-file "$runtime" "$appdir" "$APPIMAGE" > /dev/null

printf 'version %s\n' "$VERSION"
printf 'tarball %s\n' "$TARBALL"
printf 'deb %s\n' "$DEB"
printf 'appimage %s\n' "$APPIMAGE"

"$ROOT/packaging/verify.sh"
