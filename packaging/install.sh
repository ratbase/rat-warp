#!/bin/sh
# Installs Rat WARP into ~/.local. With --autostart, it also starts in the tray at login.
set -eu
cd "$(dirname "$0")"
prefix="${XDG_DATA_HOME:-$HOME/.local/share}"
install -Dm755 rat-warp "$HOME/.local/bin/rat-warp"
for png in icons/rat-warp-*.png; do
    size="${png##*-}"; size="${size%.png}"
    install -Dm644 "$png" "$prefix/icons/hicolor/${size}x${size}/apps/rat-warp.png"
done
install -Dm644 rat-warp.desktop "$prefix/applications/rat-warp.desktop"
if [ "${1:-}" = "--autostart" ]; then
    mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/autostart"
    sed 's#^Exec=rat-warp$#Exec=rat-warp --hidden#' rat-warp.desktop \
        > "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/rat-warp.desktop"
fi
gtk-update-icon-cache -q "$prefix/icons/hicolor" 2>/dev/null || true
echo "Installed rat-warp in ~/.local/bin. Make sure that this folder is on your PATH."
