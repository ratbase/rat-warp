# Features

## Terms

On first launch, Rat WARP asks you to accept Cloudflare's
[Terms of Service](https://www.cloudflare.com/application/terms/) and
[Privacy Policy](https://www.cloudflare.com/application/privacypolicy/), like the official client.
No `warp-cli` command runs before you accept. Your answer is saved in
`~/.config/rat-warp/terms-accepted`.

## Names

WARP is the name of Cloudflare's connection. On phones, the free app is called 1.1.1.1. In 2026
Cloudflare renamed its desktop WARP client to the Cloudflare One Client, but on Linux the
command is still `warp-cli` and the service is still `warp-svc`. Rat WARP drives those two, so it
works with both free WARP and Zero Trust accounts.

## Home

The home screen has no settings. It shows the on/off switch, the status, the live download and
upload speed, the latency to the Cloudflare edge, and where you exit: mode, data center, exit IP,
and if Cloudflare sees your traffic as WARP or WARP+.

When Zero Trust asks you to sign in again, a banner with a **Sign in** button shows above the
stats.

A grid of round dots surrounds the switch. It glows orange when WARP is on and grey when it is
off. A state change sends a ripple through the grid, and the dots pulse amber while WARP connects.

## Settings

Settings slide in within the same window, so the window keeps its size. The sidebar
shows page icons. Hover over an icon, a mode or the **i** next to a heading to read an
explanation.

With a Zero Trust account, your organization can lock some settings. A locked mode list or a
switch that must stay on is still shown, but dimmed. The Families filter and trusted networks only
apply to personal accounts, so Rat WARP hides them on Zero Trust.

| Page | What you can do |
| --- | --- |
| Mode | Pick one of the seven modes and the tunnel protocol (MASQUE or WireGuard). |
| Split tunnel | Add and remove rules: an IP, a CIDR range or a hostname. |
| DNS | See the query count, set the Families filter and edit the fallback domains. |
| Networks | See the active interface. Personal accounts set trusted networks, where WARP turns off. Zero Trust accounts can reach the local network for a while and pick a virtual network. |
| Diagnostics | Run a speed test against `speed.cloudflare.com` and copy the result. See the tunnel protocol, endpoint, packet loss and encryption, and what Cloudflare's trace reports. Save a `warp-diag` zip to Downloads. |
| Account | See the plan, organization and whether the device is managed. Copy the device ID and public key. Enter a WARP+ key, or on Zero Trust sign in again and apply an admin code. Stop the Cloudflare One app from opening on every connect. |
| About | A short intro, the version, and links to the source code and issues. |

The Families filter has three options: Off, Malware (blocks harmful sites through 1.1.1.2) and
Strict (also blocks adult sites, through 1.1.1.3). WARP reconnects for a moment when it changes.

## Tray and notifications

The tray menu, from top to bottom:

- The status, then the mode and latency (or the reason WARP is off).
- **Connect** or **Disconnect**.
- **Mode** and **Families filter** submenus. They are greyed out while WARP is busy, and the mode
  is greyed out when your organization locks it. Families only shows for personal accounts.
- **Open Rat WARP**, **Settings** and **Quit**.

When you close the window, Rat WARP stays in the tray. To start it in the tray at login, install
with `./install.sh --autostart`. If WARP disconnects or reconnects without your action, you get a
notification.

## Cloudflare One app

The official package also installs Cloudflare's own tray app, the Cloudflare One Client GUI. It
opens its window every time WARP connects or disconnects, and D-Bus starts it again within seconds
after you quit it. Turn off **Allow it to run** on the Account page to stop it. This runs
`systemctl --user mask --now warp-taskbar.service`. Turning it back on unmasks and starts it.

## Setup

If the client is missing, the setup screen has three steps. Rat WARP reads `/etc/os-release` to
find your distribution, and shows what it found.

1. **Install the client.**
   - Debian, Ubuntu and their derivatives (Mint, Pop!_OS and others): Rat WARP adds Cloudflare's
     APT repository and installs `cloudflare-warp`. If the repository does not list your release
     yet, it uses the newest release for your base.
   - Fedora, RHEL, Rocky and AlmaLinux: Rat WARP adds Cloudflare's DNF repository. On RHEL and
     its rebuilds, it also enables EPEL, which the client needs.
   - Arch and its derivatives: a terminal opens and builds `cloudflare-warp-bin` from the AUR with
     `paru`, `yay`, or `makepkg`. AUR packages must not build as root.
   - Other systems: a button opens Cloudflare's package page.

   Each install also starts the service, so step 2 is usually done already.
2. **Start the service** with `systemctl enable --now warp-svc`.
3. **Register** for free WARP, which connects right away, or join a Zero Trust team in your
   browser.

Steps that need root run through `pkexec`, so your desktop asks for your password.

## Why not `warp-cli debug speed-test`?

Cloudflare's test uses `warp-dex`, which needs `libpcap.so.0.8`. Arch names that library
`libpcap.so.1`, so the command fails. Rat WARP runs its own test. To fix Cloudflare's tool too:

```sh
sudo ln -sf /usr/lib/libpcap.so.1 /usr/lib/libpcap.so.0.8
```
