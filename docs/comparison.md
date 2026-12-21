# Rat WARP and the Cloudflare One Client

Cloudflare's own Linux app (the Cloudflare One Client GUI, called `warp-taskbar`) got a new
interface in 2026. This page compares it with Rat WARP, so we know what to add next. It is based
on Cloudflare's Linux changelog up to version 2026.9 and on `warp-cli` 2026.9.

## Both apps

- Connect and disconnect, from the window and the tray
- Show split tunnel rules and local domain fallback
- Trusted Wi-Fi networks for personal accounts
- Zero Trust sign-in from the browser, and sign in again when the session expires
- Pick a virtual network, when the organization offers more than one
- Reach the local network for a while, when the organization allows it
- Admin override codes, to unlock a setting for a while
- Collect diagnostics with `warp-diag`

## Only in Rat WARP

As far as Cloudflare's changelog shows.

- Installs the WARP client, starts the service and registers the device
- All seven modes and the tunnel protocol, in the window and the tray menu
- Edit split tunnel rules, fallback domains and the Families filter from the window
- Live speed, latency, data center and exit IP on the home screen
- Speed test and Cloudflare trace
- Stops the official app's window from opening on every connect

## Only in the Cloudflare One Client

- Global Acceleration and the Connectivity page, which shows the endpoints in use
- Device posture and DEX results

## Next for Rat WARP

1. Show a banner on the home screen when Zero Trust asks you to sign in again.
2. Show the tunnel and API endpoints in use, like the Connectivity page.
