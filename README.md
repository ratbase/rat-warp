# Rat WARP: a Cloudflare WARP GUI for Linux

<img src="assets/logo.png" width="96" alt="Rat WARP logo, a pixel rat">

**Rat WARP** is a free, open source desktop app for [Cloudflare WARP](https://one.one.one.one/)
and 1.1.1.1 on Linux. It turns `warp-cli` into a window and a tray icon, so you can connect,
pick a mode and change settings without the terminal. It also installs WARP for you.

<img src="docs/screenshots.png" alt="Rat WARP screens: home connected to Cloudflare WARP, connection mode, split tunnel, DNS with the Families filter, and setup">

[Download](https://github.com/ratbase/rat-warp/releases/latest) ·
[Website](https://ratbase.github.io/rat-warp/) ·
[Features](docs/features.md) ·
[Report a problem](https://github.com/ratbase/rat-warp/issues)

## Features

- **One switch** to connect and disconnect, with live speed, latency, data center and exit IP.
- **All seven modes**: WARP, WARP + DNS over HTTPS or TLS, Tunnel only, DNS only (1.1.1.1) and
  Local proxy. Switch between MASQUE and WireGuard.
- **Settings without commands**: split tunnel rules, Families filter (block malware or adult
  sites), fallback domains and trusted Wi-Fi networks.
- **Tray icon** with status, Connect, mode and filter menus. It stays in the tray when you close
  the window, and it can start at login.
- **Installs WARP for you** on Ubuntu, Debian, Mint, Fedora, RHEL, Rocky, AlmaLinux, Arch,
  Manjaro and CachyOS, then starts the service and registers the device.
- **Zero Trust ready**: join your team, and settings your organization locks show as locked.
- **Speed test** and Cloudflare trace built in.
- **Small and native**: one 12 MB AppImage written in Rust with GPUI. No Electron. Works on
  Wayland and X11.

## Install

Download `Rat_WARP-<version>-x86_64.AppImage` from the
[latest release](https://github.com/ratbase/rat-warp/releases/latest), then run:

```sh
chmod +x Rat_WARP-*-x86_64.AppImage && ./Rat_WARP-*-x86_64.AppImage
```

Or install the tarball into `~/.local`:

```sh
tar xf rat-warp-*-x86_64-linux.tar.gz
cd rat-warp-*/ && ./install.sh   # add --autostart to start in the tray at login
```

You need a 64-bit Linux with glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 or later)
and a GPU with Vulkan support. If the WARP client is not installed, Rat WARP shows a setup screen
that installs it.

## FAQ

**How do I use Cloudflare WARP on Linux without the terminal?**
Cloudflare's Linux client is mostly `warp-cli`. Open Rat WARP and turn on the switch. On first
launch it asks you to accept Cloudflare's terms, then it installs and registers WARP if needed.

**Is WARP the same as the Cloudflare One Client?**
Yes. In 2026 Cloudflare renamed its desktop WARP client to the Cloudflare One Client. WARP is
still the name of the connection, and the Linux tools are still `warp-cli` and `warp-svc`. On
phones the free app is called 1.1.1.1.

**Is Rat WARP made by Cloudflare?**
No. It is a community app that runs Cloudflare's official `warp-cli` and `warp-svc`. It sends
nothing anywhere except to Cloudflare, through the official client.

**Does it work with Cloudflare Zero Trust (Cloudflare One)?**
Yes. Join your team from the setup screen. Settings that your organization controls show as
locked.

**Cloudflare's own app keeps popping up. How do I stop it?**
The official package includes a tray app that opens its window every time WARP connects. Turn it
off on the Account page in Rat WARP.

**Is WARP a VPN?**
WARP sends your traffic through Cloudflare's network, like a VPN, but it is built for privacy and
speed, not to hide your location or let you pick a country.

## Docs

- [Features](docs/features.md): every screen, the tray and the setup steps
- [Development](docs/development.md): build, AppImage, debug flags and code layout
- [Pixel style](docs/pixel-style.md): how the dot graphics work

## License

MIT. Rat WARP is not affiliated with Cloudflare, Inc., and Cloudflare does not endorse it.
"Cloudflare" and "WARP" are trademarks of Cloudflare, Inc.
The built-in Geist fonts use the SIL Open Font License and the Lucide icons use the ISC license.
