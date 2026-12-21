//! StatusNotifierItem tray icon (KDE, GNOME with AppIndicator, most Wayland bars).

use crate::icon;
use crate::warp::{FAMILIES, MODES};
use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, RadioGroup, RadioItem, StandardItem, SubMenu};

#[derive(Clone, Copy, Debug)]
pub enum TrayCommand {
    Open,
    Settings,
    Toggle,
    Mode(&'static str),
    Families(&'static str),
    Quit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrayStatus {
    pub on: bool,
    pub connected: bool,
    pub busy: bool,
    /// "Connected", "Connecting…" and so on, as on the home screen.
    pub title: String,
    /// Mode and latency, or the reason it is off.
    pub detail: Option<String>,
    pub mode: Option<String>,
    pub mode_locked: bool,
    pub switch_locked: bool,
    /// `None` hides the filter menu, for Zero Trust accounts.
    pub families: Option<String>,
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

fn item(label: impl Into<String>, icon: &str, cmd: TrayCommand) -> MenuItem<RatTray> {
    StandardItem {
        label: label.into(),
        icon_name: icon.into(),
        activate: Box::new(move |t: &mut RatTray| t.send(cmd)),
        ..Default::default()
    }
    .into()
}

fn note(label: impl Into<String>, icon: &str) -> MenuItem<RatTray> {
    StandardItem {
        label: label.into(),
        icon_name: icon.into(),
        enabled: false,
        ..Default::default()
    }
    .into()
}

/// Submenu of radio options. `pick` turns the chosen value into a command.
fn choices(
    label: String,
    icon: &str,
    options: Vec<(&'static str, &'static str)>,
    current: Option<&str>,
    enabled: bool,
    pick: fn(&'static str) -> TrayCommand,
) -> MenuItem<RatTray> {
    let selected = options
        .iter()
        .position(|(v, _)| Some(*v) == current)
        .unwrap_or(usize::MAX);
    let values: Vec<_> = options.iter().map(|(v, _)| *v).collect();
    SubMenu {
        label,
        icon_name: icon.into(),
        submenu: vec![
            RadioGroup {
                selected,
                select: Box::new(move |t: &mut RatTray, i| t.send(pick(values[i]))),
                options: options
                    .iter()
                    .map(|(_, label)| RadioItem {
                        label: (*label).into(),
                        enabled,
                        ..Default::default()
                    })
                    .collect(),
            }
            .into(),
        ],
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for RatTray {
    fn id(&self) -> String {
        env!("CARGO_PKG_NAME").into()
    }

    fn title(&self) -> String {
        format!("Rat WARP · {}", self.status.title)
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        icon::tray_icons(self.status.connected)
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: ksni::Tray::title(self),
            description: self.status.detail.clone().unwrap_or_default(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(TrayCommand::Open);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let s = &self.status;
        let state_icon = if s.connected {
            "network-vpn"
        } else {
            "network-vpn-disconnected"
        };
        let mut menu = vec![note(&s.title, state_icon)];
        menu.extend(s.detail.as_deref().map(|d| note(d, "")));
        menu.push(MenuItem::Separator);

        let (label, icon) = if s.on {
            ("Disconnect", "network-disconnect")
        } else {
            ("Connect", "network-connect")
        };
        menu.push(
            StandardItem {
                label: label.into(),
                icon_name: icon.into(),
                enabled: !s.busy && !s.switch_locked,
                activate: Box::new(|t: &mut Self| t.send(TrayCommand::Toggle)),
                ..Default::default()
            }
            .into(),
        );

        if let Some(mode) = s.mode.as_deref() {
            menu.push(choices(
                format!("Mode: {}", crate::view::mode_title(mode)),
                "network-wired",
                MODES.iter().map(|m| (m.id, m.title)).collect(),
                Some(mode),
                !s.busy && !s.mode_locked,
                TrayCommand::Mode,
            ));
        }
        if let Some(families) = s.families.as_deref() {
            let label = FAMILIES
                .iter()
                .find(|(v, _)| *v == families)
                .map_or("Off", |(_, l)| l);
            menu.push(choices(
                format!("Families filter: {label}"),
                "security-high",
                FAMILIES.to_vec(),
                Some(families),
                !s.busy,
                TrayCommand::Families,
            ));
        }

        menu.extend([
            MenuItem::Separator,
            item("Open Rat WARP", "window", TrayCommand::Open),
            item("Settings", "configure", TrayCommand::Settings),
            MenuItem::Separator,
            item("Quit", "application-exit", TrayCommand::Quit),
        ]);
        menu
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
            title: "Checking…".into(),
            ..Default::default()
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
