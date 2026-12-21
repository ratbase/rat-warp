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
Ubuntu 22.04 Docker image, so the AppImage runs on glibc 2.35 and newer. You need Docker.

## Release

Bump `version` in `Cargo.toml`, add a `<release>` line to `packaging/rat-warp.appdata.xml`, and
update the version in `site/index.html`. Run `packaging/appimage.sh`, then upload the AppImage, the
tarball and `SHA256SUMS` with `gh release create`. The website in `site/` deploys to GitHub
Pages on each push to `master`.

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
