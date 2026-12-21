# Rat WARP

<img src="assets/logo.png" width="128" alt="Rat WARP logo: a rat that runs through warp lines">

Rat WARP is a desktop app for [Cloudflare WARP](https://one.one.one.one/) on Linux. It uses
[GPUI](https://www.gpui.rs/), the UI framework of the Zed editor, and draws with the GPU.

Cloudflare's Linux client has a small tray icon (`warp-taskbar`) and a command line tool
(`warp-cli`). Rat WARP adds a full window to the official client. It does not replace or include
Cloudflare software. Each action runs through `warp-cli`.

<img src="docs/home.png" width="320" alt="Home screen"> <img src="docs/settings.png" width="520" alt="Settings, DNS page">

## Features

The home screen has no settings. It shows:

- an on/off switch and the status in plain words
- the live download and upload speed
- the latency to the Cloudflare edge
- the mode, the data center, the exit IP, and if Cloudflare sees your traffic as WARP or WARP+

The app listens to `warp-cli -l status`, so a status change shows immediately.

A grid of round dots surrounds the switch. The dots glow orange when WARP is on and grey when it
is off. When the state changes, a ripple moves through the grid. While WARP connects, the dots
pulse in amber. The motion uses easings from anime.js (`outExpo` and a spring) and a short
stagger when the traffic tiles appear.

The **Settings** button opens one page for each topic. To read an explanation, hover over a mode
or over the **i** next to a heading. Rat WARP hides the settings that your Zero Trust organization
controls.

| Page | What you can do |
| --- | --- |
| Mode | Pick one of the seven modes and the tunnel protocol (MASQUE or WireGuard). |
| Split tunnel | Add and remove rules: an IP, a CIDR range or a hostname. |
| DNS | See the query count, set the Families filter and edit the fallback domains. |
| Networks | See the active interface, Wi-Fi SSID, local IP and gateway. Set the trusted networks, where WARP turns off. |
| Diagnostics | Run a speed test against `speed.cloudflare.com` and copy the result. See what `cloudflare.com/cdn-cgi/trace` reports for this device. |
| Account | See the plan, organization, managed and always-on flags. Copy the device ID and public key. |

The tray icon shows if WARP is connected. Its menu has Connect or Disconnect, Open and Quit. When
you close the window, Rat WARP stays in the tray. If WARP disconnects or reconnects without your
action, you get a desktop notification.

### Why not `warp-cli debug speed-test`?

Cloudflare's speed test uses `warp-dex`, and `warp-dex` needs `libpcap.so.0.8`. Arch-based
distributions name that library `libpcap.so.1`. Thus the command always fails with "Speed test
failed for all interfaces". Rat WARP runs its own test. To make Cloudflare's tool work too, link
the library to the name that it expects:

```sh
sudo ln -sf /usr/lib/libpcap.so.1 /usr/lib/libpcap.so.0.8
```

## Requirements

Rat WARP controls Cloudflare's official client (`warp-cli` and the `warp-svc` daemon). If the
client is not installed, Rat WARP opens a setup screen with three steps:

1. **Install the client.** On Debian, Ubuntu, Fedora and RHEL, Rat WARP adds Cloudflare's package
   repository and installs `cloudflare-warp`. To see the commands, click **Show commands**. On
   Arch-based systems, Rat WARP opens a terminal that runs `paru` or `yay`. AUR packages must not
   build as root.
2. **Start the service** with `systemctl enable --now warp-svc`.
3. **Register the device** for free WARP, or join a Zero Trust team. To join a team, you sign in
   with your browser.

The steps that need root run through `pkexec`, so your desktop shows its usual password dialog.
Rat WARP itself never runs as root. You also need Wayland or X11, and a GPU with Vulkan support.

## Install

Download `rat-warp-<version>-x86_64-linux.tar.gz` from the
[releases page](https://github.com/ratbase/rat-warp/releases), then run:

```sh
tar xf rat-warp-*-x86_64-linux.tar.gz
./install.sh            # installs to ~/.local (binary, icons, menu entry)
```

To start Rat WARP in the tray when you log in, run `./install.sh --autostart`.

## Build from source

GPUI 0.3 uses a standard library feature that stable Rust does not have yet. Thus this repository
pins a nightly toolchain in `rust-toolchain.toml`. With `rustup` installed, run:

```sh
cargo build --release
./target/release/rat-warp
```

On Debian or Ubuntu, you also need the GPUI system libraries:

```sh
sudo apt install libxkbcommon-dev libwayland-dev libvulkan-dev libfontconfig-dev libxcb1-dev
```

## Development

- `RAT_WARP_PAGE=dns cargo run` opens a settings page (`mode`, `split-tunnel`, `dns`, `networks`,
  `diagnostics`, `account`).
- `rat-warp --hidden` starts in the tray and does not open the window.
- `RAT_WARP_PREVIEW_SETUP=1 cargo run` shows the setup screen, also when the client is installed.
- `cargo test` runs the unit tests.
- `python3 assets/logo.py` makes the logo and icons again from the ASCII grid.

| File | Purpose |
| --- | --- |
| `src/warp.rs` | Runs `warp-cli` and reads its JSON output |
| `src/state.rs` | Shared state, polling, live updates, notifications |
| `src/view.rs` | The window: home screen, settings pages and setup screen |
| `src/speedtest.rs` | Speed test and trace against Cloudflare's public endpoints |
| `src/motion.rs` | Easings, entrance animations and the dot field |
| `src/theme.rs` | Kumo color tokens, fonts and the UI components |
| `src/input.rs` | Single-line text field |
| `src/setup.rs` | Install, service and registration steps |
| `src/tray.rs` | Tray icon and menu |
| `src/icon.rs` | Logo pixels for the window and tray icons |

## License

MIT. Rat WARP is not affiliated with Cloudflare, Inc., and Cloudflare does not endorse it.
"Cloudflare" and "WARP" are trademarks of Cloudflare, Inc.
