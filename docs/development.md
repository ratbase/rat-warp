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

## Flags

- `rat-warp --hidden` starts in the tray.
- `RAT_WARP_PAGE=dns` opens a settings page (`mode`, `split-tunnel`, `dns`, `networks`,
  `diagnostics`, `account`).
- `RAT_WARP_PREVIEW_SETUP=1` shows the setup screen.
- `python3 assets/logo.py` makes the logo and icons again from `assets/logo.txt`.

## Code

| File | Purpose |
| --- | --- |
| `src/warp.rs` | Runs `warp-cli` and reads its JSON output |
| `src/state.rs` | Shared state, polling, live updates, notifications |
| `src/view.rs` | Home screen, settings pages and setup screen |
| `src/motion.rs` | Easings, entrance animations and the dot field |
| `src/speedtest.rs` | Speed test and trace against Cloudflare's endpoints |
| `src/theme.rs` | Kumo colors, fonts and UI components |
| `src/assets.rs` | Built-in Geist fonts and Lucide icons |
| `src/setup.rs` | Install, service and registration steps |
| `src/tray.rs`, `src/icon.rs` | Tray icon, menu and logo pixels |
| `src/input.rs` | Single-line text field |
