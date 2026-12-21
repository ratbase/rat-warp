# Rat WARP

<img src="assets/logo.png" width="96" alt="Rat WARP logo">

A desktop app for [Cloudflare WARP](https://one.one.one.one/) on Linux, built with
[GPUI](https://www.gpui.rs/). It adds a window and a tray icon to Cloudflare's official client.
Each action runs through `warp-cli`.

<img src="docs/home.png" width="300" alt="Home screen"> <img src="docs/settings.png" width="500" alt="Settings, DNS page">

## Install

Download the latest `rat-warp-<version>-x86_64-linux.tar.gz` from the
[releases page](https://github.com/ratbase/rat-warp/releases), then run:

```sh
tar xf rat-warp-*-x86_64-linux.tar.gz
cd rat-warp-*/ && ./install.sh   # add --autostart to start in the tray at login
```

If the WARP client is not installed, Rat WARP opens a setup screen that installs it, starts the
service and registers the device. You need Wayland or X11 and a GPU with Vulkan support.

## Docs

- [Features](docs/features.md): what each screen does
- [Development](docs/development.md): build, debug flags and code layout
- [Pixel style](docs/pixel-style.md): how the dot graphics work

## License

MIT. Rat WARP is not affiliated with Cloudflare, Inc., and Cloudflare does not endorse it.
"Cloudflare" and "WARP" are trademarks of Cloudflare, Inc.
The built-in Geist fonts use the SIL Open Font License and the Lucide icons use the ISC license.
