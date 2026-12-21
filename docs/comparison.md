# Rat WARP and the Cloudflare One Client

Cloudflare's own Linux app (the Cloudflare One Client GUI, called `warp-taskbar`) got a new
interface in 2026. This page compares it with Rat WARP on speed, memory and features. The
feature list is based on Cloudflare's Linux changelog up to version 2026.9.

## Performance

Measured on CachyOS (KDE Plasma, Wayland) with WARP connected, Rat WARP 0.11 and Cloudflare One
Client 2026.9.3927. Each app ran alone for 12 seconds, then for 30 seconds of idle. Memory is
PSS, which splits shared libraries fairly between processes. Numbers include child processes.

| | Rat WARP, tray only | Rat WARP, window open | Cloudflare One Client GUI, as started |
| --- | --- | --- | --- |
| Memory (PSS) | 24 MB | 72 MB | 147 MB |
| Memory (RSS) | 31 MB | 106 MB | 202 MB |
| Processes | 2 | 2 | 4 |
| Threads | 25 | 37 | 69 |
| Idle CPU | 0.1% | 0.2% | under 0.1% |
| On disk | 30 MB (12 MB AppImage) | | 48 MB |

The Cloudflare One Client GUI is a Flutter app. Rat WARP is one Rust binary that draws with the
GPU. Its window costs more memory than the tray alone, because GPUI keeps the window's GPU
buffers and fonts in memory. Rat WARP polls `warp-cli` once a second while connected, which is
most of its idle CPU.

To repeat the test, run each app and read `/proc/<pid>/smaps_rollup` and `/proc/<pid>/stat`.

## Features

Both apps:

- Connect and disconnect, from the window and the tray
- Split tunnel rules, local domain fallback and trusted Wi-Fi
- Zero Trust sign-in, a banner when you need to sign in again, and admin override codes
- Local network access and virtual networks, when the organization allows them
- Tunnel details (protocol, endpoint, loss, encryption) and a `warp-diag` zip

Only in Rat WARP:

- Installs the WARP client, starts the service and registers the device
- All seven modes and the tunnel protocol, also in the tray menu
- Live speed, latency, data center and exit IP on the home screen
- Speed test and Cloudflare trace
- Stops the official app's window from opening on every connect

Only in the Cloudflare One Client:

- Global Acceleration (China Express) endpoint choice
- Device posture and DEX results for Zero Trust admins
