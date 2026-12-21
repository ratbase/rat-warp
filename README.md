# rat-warp

<img src="assets/logo.png" width="128" alt="rat-warp logo: an ASCII rat dashing through warp streaks">

```text
             oo     
            o##o    
====     ########   
       ###########  
===  #########o#### 
    ################
--  ##############  
   ############     
  ~~ ##     ##      
~~                  
```

A native desktop client for [Cloudflare WARP](https://one.one.one.one/) on Linux, built with
[GPUI](https://www.gpui.rs/) (the GPU-accelerated UI framework behind the Zed editor).

Cloudflare's own Linux client includes a small tray icon (`warp-taskbar`) and the `warp-cli`
command line tool. rat-warp adds a full window on top of the official client. It does not replace
or bundle any Cloudflare software. Every action runs through `warp-cli`.

<img src="docs/status.png" width="360" alt="Status screen"> <img src="docs/setup.png" width="360" alt="Setup screen">

## Features

- **Status:** a large on/off switch that flips the moment you click it, with plain-language status.
- **Live updates:** listens to `warp-cli -l status`, so status changes show up immediately.
  Tunnel stats refresh every second while connected.
- **Tunnel stats:** download and upload speed, latency to the Cloudflare edge, packet loss,
  protocol, the edge IP and the time since the last handshake.
- **Speed test:** runs `warp-cli debug speed-test` from the Status tab.
- **Mode:** all seven operating modes, with a one-line description each, plus the tunnel protocol
  (MASQUE or WireGuard). Settings your Zero Trust organization controls are shown as read-only,
  with an explanation.
- **Network:** the active interface, Wi-Fi SSID, local IP and gateway. Add and remove split
  tunnel rules (IP, CIDR or hostname) and fallback domains. Set the Families DNS filter and
  trusted networks where WARP turns itself off (personal accounts).
- **Account:** plan, organization, managed and always-on flags, and the device ID and public key.
  Click either value to copy it.
- **Tray icon:** shows whether WARP is connected, with Connect/Disconnect, Open and Quit.
  Closing the window keeps rat-warp running in the tray.
- **Notifications:** a desktop notification when WARP drops or reconnects on its own.

## Requirements

rat-warp controls Cloudflare's official client (`warp-cli` and the `warp-svc` daemon). If it is
missing, rat-warp opens a setup screen with three steps:

1. **Install the client.** On Debian, Ubuntu, Fedora and RHEL, rat-warp adds Cloudflare's package
   repository and installs `cloudflare-warp`. Click **Show commands** to see exactly what runs.
   On Arch-based systems it opens a terminal running `paru` or `yay`, because AUR packages must
   not be built as root.
2. **Start the service** with `systemctl enable --now warp-svc`.
3. **Register the device**, either for free WARP or by joining a Zero Trust team (your browser
   opens to sign in).

Steps that need root run through `pkexec`, so your desktop shows its normal password dialog.
rat-warp itself never runs as root. You also need Wayland or X11, and a GPU that supports Vulkan.

## Install

Download `rat-warp-<version>-x86_64-linux.tar.gz` from the
[releases page](https://github.com/ratbase/rat-warp/releases), then run:

```sh
tar xf rat-warp-*-x86_64-linux.tar.gz
./install.sh            # installs to ~/.local (binary, icons, menu entry)
```

To start rat-warp in the tray when you log in, run `./install.sh --autostart`.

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
- `rat-warp --hidden` starts in the tray without opening the window.
- `RAT_WARP_PREVIEW_SETUP=1 cargo run` shows the setup screen even when everything is installed.
- `cargo test` runs the unit tests.
- `python3 assets/logo.py` regenerates the logo and icons from the ASCII grid.

| File | Purpose |
| --- | --- |
| `src/warp.rs` | Runs `warp-cli` and parses its JSON output |
| `src/state.rs` | Shared state, polling, live updates, notifications |
| `src/view.rs` | The window and its four tabs |
| `src/theme.rs` | Kumo color tokens, fonts and the component kit |
| `src/input.rs` | Single-line text field |
| `src/setup.rs` | Install, service and registration steps |
| `src/tray.rs` | Tray icon and menu |
| `src/icon.rs` | Embedded logo pixels |

## License

MIT. rat-warp is not affiliated with or endorsed by Cloudflare, Inc. "Cloudflare" and "WARP" are
trademarks of Cloudflare, Inc.
