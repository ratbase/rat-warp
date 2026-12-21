//! Logo pixels for the window icon and the tray.

use std::sync::{Arc, OnceLock};

const PNG_256: &[u8] = include_bytes!("../assets/icons/rat-warp-256.png");
const PNG_32: &[u8] = include_bytes!("../assets/icons/rat-warp-32.png");
const PNG_64: &[u8] = include_bytes!("../assets/icons/rat-warp-64.png");

fn decode(bytes: &[u8]) -> image::RgbaImage {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .expect("bundled icon is a valid PNG")
        .to_rgba8()
}

pub fn window_icon() -> Arc<image::RgbaImage> {
    Arc::new(decode(PNG_256))
}

/// Tray pixmaps in ARGB32 network byte order. Inactive icons are grey and dimmed.
pub fn tray_icons(active: bool) -> Vec<ksni::Icon> {
    static ON: OnceLock<Vec<ksni::Icon>> = OnceLock::new();
    static OFF: OnceLock<Vec<ksni::Icon>> = OnceLock::new();
    let cell = if active { &ON } else { &OFF };
    cell.get_or_init(|| build_tray_icons(active)).clone()
}

fn build_tray_icons(active: bool) -> Vec<ksni::Icon> {
    [PNG_32, PNG_64]
        .iter()
        .map(|bytes| {
            let img = decode(bytes);
            let data = img
                .pixels()
                .flat_map(|p| {
                    let [r, g, b, a] = p.0;
                    if active {
                        [a, r, g, b]
                    } else {
                        let l = ((r as u16 * 3 + g as u16 * 6 + b as u16) / 10) as u8;
                        [a / 2 + a / 4, l, l, l]
                    }
                })
                .collect();
            ksni::Icon {
                width: img.width() as i32,
                height: img.height() as i32,
                data,
            }
        })
        .collect()
}
