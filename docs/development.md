# Development

GPUI 0.3 needs a nightly Rust feature, so `rust-toolchain.toml` pins nightly.

```sh
cargo build --release
./target/release/rat-warp
```

On Debian or Ubuntu, install the GPUI system libraries first:

```sh
sudo apt install libxkbcommon-dev libwayland-dev libvulkan-dev libfontconfig-dev libxcb1-dev
```

## AppImage

`packaging/appimage.sh` builds `dist/Rat_WARP-<version>-x86_64.AppImage`. It compiles inside an
Ubuntu 22.04 Docker image, so the AppImage runs on glibc 2.35 and newer. You need Docker. The
build uses `target/appimage` and caches downloads in `~/.cache/rat-warp-appimage`. The AppImage
includes the AppStream metadata from `packaging/rat-warp.appdata.xml`.

## Release

1. Bump `version` in `Cargo.toml`, add a `<release>` line to `packaging/rat-warp.appdata.xml`,
   and update the version in `site/index.html` (the page text and the JSON-LD).
2. Run `packaging/appimage.sh`.
3. Copy `target/appimage/release/rat-warp`, `packaging/install.sh`, `packaging/rat-warp.desktop`,
   `assets/icons`, `LICENSE` and `README.md` into `rat-warp-<version>/`, then pack it as
   `rat-warp-<version>-x86_64-linux.tar.gz`.
4. Write `SHA256SUMS` for both files and upload all three with `gh release create`.

## Website

`site/` is a single static page. `.github/workflows/pages.yml` deploys it to
<https://ratbase.github.io/rat-warp/> on each push to `master`. Keep
`site/google520fb50d66892801.html`: Google Search Console uses it to verify the site.

## Screenshots

Take screenshots with a throwaway config, so your own settings stay untouched. The folder needs a
`rat-warp/terms-accepted` file to skip the terms screen.

```sh
XDG_CONFIG_HOME=/tmp/rwcfg RAT_WARP_PAGE=mode ./target/release/rat-warp
```

The screens live in `docs/` and `site/` (`home`, `mode`, `split-tunnel`, `dns`, `setup`).
`docs/screenshots.png` is the README strip:

```sh
magick docs/{home,mode,split-tunnel,dns,setup}.png -background none +append docs/screenshots.png
```

Leave out the Diagnostics page. Its trace shows your country.

## Flags

- `rat-warp --hidden` starts in the tray.
- `RAT_WARP_PAGE=dns` opens a page (`mode`, `split-tunnel`, `dns`, `networks`, `diagnostics`,
  `account`, `about`).
- `RAT_WARP_PREVIEW_SETUP=1` shows the setup screen.
- `RAT_WARP_PREVIEW_TERMS=1` shows the terms screen.
- `python3 assets/logo.py` makes the logo and icons again from `assets/logo.txt`.

## Code

| File | Purpose |
| --- | --- |
| `src/main.rs` | Opens the terms screen or the main window, starts the tray and state |
| `src/warp.rs` | Runs `warp-cli`, reads its output, and turns the Cloudflare One app on or off |
| `src/state.rs` | Shared state, polling, live updates, notifications |
| `src/view.rs` | Home screen, settings pages, setup and terms screens |
| `src/motion.rs` | Easings, entrance animations and the dot field |
| `src/speedtest.rs` | Speed test and trace against Cloudflare's endpoints |
| `src/theme.rs` | Kumo colors, fonts and UI components |
| `src/assets.rs` | Built-in Geist fonts and Lucide icons |
| `src/setup.rs` | Install, service and registration steps |
| `src/terms.rs` | Saves that the user accepted Cloudflare's terms |
| `src/tray.rs`, `src/icon.rs` | Tray icon and menu (StatusNotifierItem), logo pixels |
| `src/input.rs` | Single-line text field |
