# rat-warp

A native desktop client for [Cloudflare WARP](https://one.one.one.one/) on Linux, built with
[GPUI](https://www.gpui.rs/) (the GPU-accelerated UI framework behind the Zed editor).

Cloudflare's own Linux client includes a small tray icon (`warp-taskbar`) and the `warp-cli`
command line tool. rat-warp adds a full window on top of the official client. It does not replace
or bundle any Cloudflare software. Every action runs through `warp-cli`.

![Status screen](docs/status.png)

## Features

- **Status:** a large on/off switch that flips the moment you click it, with plain-language status.
- **Live tunnel stats:** download and upload speed, latency to the Cloudflare edge, packet loss,
  protocol (WireGuard or MASQUE), the edge IP and the time since the last handshake.
- **Mode:** all seven operating modes, with a one-line description each. If your
  Zero Trust organization doesn't let you switch modes, the list is shown as read-only with an
  explanation.
- **Network:** the active interface, Wi-Fi SSID, local IP and gateway, split tunnel rules
  (collapsed when long), DNS query counts and fallback domains.
- **Account:** plan (free, WARP+ or Zero Trust), organization, managed/always-on flags, and the
  device ID and public key. Click either value to copy it.

rat-warp checks the connection status every second and reloads settings, account and network
details every 5 seconds.

## Requirements

- The official Cloudflare WARP client (`warp-cli` and a running `warp-svc` daemon):
  - Arch / CachyOS: `paru -S cloudflare-warp-bin`
  - Debian, Ubuntu, Fedora, RHEL: see <https://pkg.cloudflareclient.com/>
  - Start the daemon with `sudo systemctl enable --now warp-svc`
  - Register once with `warp-cli registration new`
- Wayland or X11, with a GPU that supports Vulkan.

## Install

Download `rat-warp-<version>-x86_64-linux.tar.gz` from the
[releases page](https://github.com/ratbase/rat-warp/releases), then run:

```sh
tar xf rat-warp-*-x86_64-linux.tar.gz
install -Dm755 rat-warp ~/.local/bin/rat-warp
install -Dm644 rat-warp.desktop ~/.local/share/applications/rat-warp.desktop
```

## Build from source

GPUI 0.3 uses a standard library feature that is not yet in stable Rust, so this repository
pins a nightly toolchain in `rust-toolchain.toml`. With `rustup` installed, run:

```sh
cargo build --release
./target/release/rat-warp
```

On Debian or Ubuntu you also need the GPUI system libraries:

```sh
sudo apt install libxkbcommon-dev libwayland-dev libvulkan-dev libfontconfig-dev libxcb1-dev
```

## Development

- `RAT_WARP_TAB=network cargo run` opens a specific tab (`status`, `mode`, `network`, `account`).
- `cargo test` runs the formatting and parsing unit tests.
- `src/warp.rs` wraps `warp-cli` and parses its JSON output. `src/main.rs` contains the views.
  `src/theme.rs` holds colors, fonts and the shared layout helpers.

## License

MIT. rat-warp is not affiliated with or endorsed by Cloudflare, Inc. "Cloudflare" and "WARP" are
trademarks of Cloudflare, Inc.
