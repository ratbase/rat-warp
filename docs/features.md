# Features

## Home

The home screen has no settings. It shows the on/off switch, the status, the live download and
upload speed, the latency to the Cloudflare edge, and where you exit: mode, data center, exit IP,
and if Cloudflare sees your traffic as WARP or WARP+.

A grid of round dots surrounds the switch. It glows orange when WARP is on and grey when it is
off. A state change sends a ripple through the grid, and the dots pulse amber while WARP connects.

## Settings

Settings open in the same window, so the window keeps its size. A narrow window shows only the
page icons in the sidebar. Hover over an icon, a mode or the **i** next to a heading to read an
explanation. On the Mode page, options that your Zero Trust organization controls show but are
dimmed. Rat WARP hides the other settings that your organization controls.

| Page | What you can do |
| --- | --- |
| Mode | Pick one of the seven modes and the tunnel protocol (MASQUE or WireGuard). |
| Split tunnel | Add and remove rules: an IP, a CIDR range or a hostname. |
| DNS | See the query count, set the Families filter and edit the fallback domains. |
| Networks | See the active interface and set the trusted networks, where WARP turns off. |
| Diagnostics | Run a speed test against `speed.cloudflare.com` and copy the result. See what Cloudflare's trace reports for this device. |
| Account | See the plan and organization. Copy the device ID and public key. |
| About | A short intro, the version, and links to the source code and issues. |

## Tray and notifications

The tray menu has Connect or Disconnect, Open and Quit. When you close the window, Rat WARP stays
in the tray. If WARP disconnects or reconnects without your action, you get a notification.

## Setup

If the client is missing, the setup screen has three steps:

1. **Install the client.** On Debian, Ubuntu, Fedora and RHEL, Rat WARP adds Cloudflare's
   repository and installs `cloudflare-warp`. On Arch, it opens a terminal that runs `paru` or
   `yay`, because AUR packages must not build as root.
2. **Start the service** with `systemctl enable --now warp-svc`.
3. **Register** for free WARP, or join a Zero Trust team in your browser.

Steps that need root run through `pkexec`, so your desktop asks for your password.

## Why not `warp-cli debug speed-test`?

Cloudflare's test uses `warp-dex`, which needs `libpcap.so.0.8`. Arch names that library
`libpcap.so.1`, so the command fails. Rat WARP runs its own test. To fix Cloudflare's tool too:

```sh
sudo ln -sf /usr/lib/libpcap.so.1 /usr/lib/libpcap.so.0.8
```
