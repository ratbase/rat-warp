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

- One switch with live speed, latency, data center and exit IP
- All seven WARP modes, split tunnel, Families filter and fallback domains
- Tray menu, and a setup screen that installs WARP for you
- Works with free WARP and Zero Trust, on Wayland and X11
- About 24 MB of memory in the tray, a sixth of Cloudflare's own app ([comparison](docs/comparison.md))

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

## Docs

- [Features](docs/features.md): every screen, the tray and the setup steps
- [Development](docs/development.md): build, AppImage, debug flags and code layout
- [Comparison](docs/comparison.md): Rat WARP next to the Cloudflare One Client
- [Pixel style](docs/pixel-style.md): how the dot graphics work

## License

MIT. Rat WARP is not affiliated with Cloudflare, Inc., and Cloudflare does not endorse it.
"Cloudflare" and "WARP" are trademarks of Cloudflare, Inc.
The built-in Geist fonts use the SIL Open Font License and the Lucide icons use the ISC license.
