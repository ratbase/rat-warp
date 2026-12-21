#!/bin/sh
# Builds dist/Rat_WARP-<version>-x86_64.AppImage.
# Compiles inside Ubuntu 22.04 so the AppImage runs on glibc 2.35 and newer.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cache="${XDG_CACHE_HOME:-$HOME/.cache}/rat-warp-appimage"
mkdir -p "$cache/cargo" dist
docker build -q -t rat-warp-build packaging >/dev/null

docker run --rm -u "$(id -u):$(id -g)" \
    -v "$PWD:/src" -v "$cache:/cache" -w /src \
    -e HOME=/cache -e CARGO_HOME=/cache/cargo -e RUSTUP_HOME=/cache/rustup \
    -e CARGO_TARGET_DIR=/src/target/appimage \
    rat-warp-build sh -c '
        [ -x /cache/cargo/bin/cargo ] || curl -sSf https://sh.rustup.rs | sh -s -- -y -q --default-toolchain none --no-modify-path
        /cache/cargo/bin/cargo build --release --locked'

appdir=target/appimage/AppDir
rm -rf -- "$appdir"
install -Dm755 target/appimage/release/rat-warp "$appdir/usr/bin/rat-warp"
for png in assets/icons/rat-warp-*.png; do
    size="${png##*-}"; size="${size%.png}"
    install -Dm644 "$png" "$appdir/usr/share/icons/hicolor/${size}x${size}/apps/rat-warp.png"
done
install -Dm644 packaging/rat-warp.desktop "$appdir/usr/share/applications/rat-warp.desktop"
install -Dm644 packaging/rat-warp.appdata.xml "$appdir/usr/share/metainfo/rat-warp.appdata.xml"
cp packaging/rat-warp.desktop "$appdir/"
cp assets/icons/rat-warp-256.png "$appdir/rat-warp.png"
ln -s usr/bin/rat-warp "$appdir/AppRun"

tool="$cache/appimagetool"
[ -x "$tool" ] || {
    curl -sSfL -o "$tool" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
    chmod +x "$tool"
}
ARCH=x86_64 "$tool" -n "$appdir" "dist/Rat_WARP-$version-x86_64.AppImage" >/dev/null
echo "dist/Rat_WARP-$version-x86_64.AppImage"
