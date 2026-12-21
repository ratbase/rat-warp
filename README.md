# Rat WARP

<img src="assets/logo.png" width="96" alt="Rat WARP logo">

[Cloudflare WARP](https://one.one.one.one/) for your Linux desktop. No terminal needed.

<img src="docs/home.png" width="300" alt="Home screen"> <img src="docs/settings.png" width="500" alt="Settings, DNS page">

## Install

Download the latest `Rat_WARP-<version>-x86_64.AppImage` from the
[releases page](https://github.com/ratbase/rat-warp/releases), then run:

```sh
chmod +x Rat_WARP-*-x86_64.AppImage && ./Rat_WARP-*-x86_64.AppImage
```

Or install the tarball into `~/.local`:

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
