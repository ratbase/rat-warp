//! StatusNotifierItem tray icon (KDE, GNOME with AppIndicator, most Wayland bars).

use crate::icon;
use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};

#[derive(Clone, Copy, Debug)]
pub enum TrayCommand {
    Open,
    Toggle,
    Quit,
}

#[derive(Clone, Debug, Default)]
pub struct TrayStatus {
    pub connected: bool,
    pub label: String,
}

struct RatTray {
    status: TrayStatus,
    tx: async_channel::Sender<TrayCommand>,
}

impl RatTray {
    fn send(&self, cmd: TrayCommand) {
        let _ = self.tx.try_send(cmd);
    }
}

impl ksni::Tray for RatTray {
    fn id(&self) -> String {
        env!("CARGO_PKG_NAME").into()
    }

    fn title(&self) -> String {
        format!("Rat WARP · {}", self.status.label)
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        icon::tray_icons(self.status.connected)
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: format!("Rat WARP · {}", self.status.label),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(TrayCommand::Open);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let toggle = if self.status.connected {
            "Disconnect"
        } else {
            "Connect"
        };
        vec![
            StandardItem {
                label: format!("Rat WARP · {}", self.status.label),
                enabled: false,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: toggle.into(),
                activate: Box::new(|t: &mut Self| t.send(TrayCommand::Toggle)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Open Rat WARP".into(),
                activate: Box::new(|t: &mut Self| t.send(TrayCommand::Open)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|t: &mut Self| t.send(TrayCommand::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

#[derive(Clone)]
pub struct TrayHandle(ksni::blocking::Handle<RatTray>);

impl TrayHandle {
    pub fn set_status(&self, status: TrayStatus) {
        self.0.update(|t| t.status = status);
    }
}

/// Returns `None` when no tray host is running (for example stock GNOME).
pub fn spawn() -> Option<(TrayHandle, async_channel::Receiver<TrayCommand>)> {
    let (tx, rx) = async_channel::unbounded();
    let tray = RatTray {
        status: TrayStatus {
            connected: false,
            label: "Checking".into(),
        },
        tx,
    };
    match tray.spawn() {
        Ok(handle) => Some((TrayHandle(handle), rx)),
        Err(err) => {
            eprintln!("rat-warp: tray unavailable: {err}");
            None
        }
    }
}
