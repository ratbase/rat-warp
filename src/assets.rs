//! Fonts and icons built into the binary, so the app looks the same on every system.
//! Geist is under the SIL Open Font License, the Lucide icons under ISC.

use gpui::{App, AssetSource, SharedString};
use std::borrow::Cow;

const FONTS: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/Geist-Regular.ttf"),
    include_bytes!("../assets/fonts/Geist-Medium.ttf"),
    include_bytes!("../assets/fonts/Geist-SemiBold.ttf"),
    include_bytes!("../assets/fonts/GeistMono-Regular.ttf"),
    include_bytes!("../assets/fonts/GeistMono-Medium.ttf"),
    include_bytes!("../assets/fonts/GeistPixel-Circle.otf"),
];

pub fn load_fonts(cx: &App) {
    let fonts = FONTS.iter().map(|f| Cow::Borrowed(*f)).collect();
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        eprintln!("rat-warp: could not load built-in fonts: {err:#}");
    }
}

macro_rules! icons {
    ($($variant:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Icon { $($variant),* }

        impl Icon {
            const ALL: &[Icon] = &[$(Icon::$variant),*];

            pub fn path(self) -> &'static str {
                match self { $(Icon::$variant => concat!("ui/", $file, ".svg")),* }
            }

            fn bytes(self) -> &'static [u8] {
                match self { $(Icon::$variant => include_bytes!(concat!("../assets/ui/", $file, ".svg"))),* }
            }
        }
    };
}

icons! {
    Settings => "settings",
    Back => "chevron-left",
    Route => "route",
    Split => "split",
    Globe => "globe",
    Wifi => "wifi",
    Activity => "activity",
    User => "user-round",
    Copy => "copy",
    Check => "check",
    Close => "x",
    Plus => "plus",
    Info => "info",
    Refresh => "refresh-cw",
    Gauge => "gauge",
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(Icon::ALL
            .iter()
            .find(|i| i.path() == path)
            .map(|i| Cow::Borrowed(i.bytes())))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Icon::ALL.iter().map(|i| i.path().into()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_an_svg() {
        for icon in Icon::ALL {
            assert!(std::str::from_utf8(icon.bytes()).unwrap().contains("<svg"));
        }
    }
}
