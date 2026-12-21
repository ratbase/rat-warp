mod assets;
mod icon;
mod input;
mod motion;
mod setup;
mod speedtest;
mod state;
mod terms;
mod theme;
mod tray;
mod view;
mod warp;

use gpui::{
    App, Bounds, Entity, QuitMode, TitlebarOptions, Window, WindowBounds, WindowOptions,
    prelude::*, px, size,
};
use state::WarpState;
use tray::TrayCommand;
use view::{MainView, TermsView};

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            MainView::window_size(),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("Rat WARP".into()),
            ..Default::default()
        }),
        app_id: Some(env!("CARGO_PKG_NAME").into()),
        window_min_size: Some(size(px(380.), px(440.))),
        icon: Some(icon::window_icon()),
        ..Default::default()
    }
}

fn open<V: Render>(cx: &mut App, build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static) {
    cx.open_window(window_options(cx), build)
        .detach_and_log_err(cx);
    cx.activate(true);
}

fn open_window(state: &Entity<WarpState>, cx: &mut App) {
    let activated = cx.windows().into_iter().any(|w| {
        w.update(cx, |_, window, _| window.activate_window())
            .is_ok()
    });
    if !activated {
        let state = state.clone();
        open(cx, |_, cx| cx.new(|cx| MainView::new(state, cx)));
    }
}

/// Starts the tray and the WARP state. Runs only after the terms are accepted, because
/// every `warp-cli` call accepts them on the user's behalf.
fn start(cx: &mut App) -> Entity<WarpState> {
    let tray = tray::spawn();
    let has_tray = tray.is_some();
    let (handle, commands) = tray.unzip();
    let state = cx.new(|cx| WarpState::new(handle, cx));

    if let Some(commands) = commands {
        let state = state.clone();
        cx.spawn(async move |cx| {
            while let Ok(cmd) = commands.recv().await {
                cx.update(|cx| match cmd {
                    TrayCommand::Open => open_window(&state, cx),
                    TrayCommand::Settings => {
                        open_window(&state, cx);
                        for w in cx.windows() {
                            if let Some(w) = w.downcast::<MainView>() {
                                w.update(cx, |v, _, cx| v.open_settings(cx)).ok();
                            }
                        }
                    }
                    TrayCommand::Toggle => state.update(cx, |s, cx| s.toggle(cx)),
                    TrayCommand::Mode(mode) => {
                        state.update(cx, |s, cx| s.run(move || warp::set_mode(mode), cx))
                    }
                    TrayCommand::Families(v) => {
                        state.update(cx, |s, cx| s.run(move || warp::set_families(v), cx))
                    }
                    TrayCommand::Quit => cx.quit(),
                });
            }
        })
        .detach();
    }

    // With a tray, closing the window hides to the tray instead of quitting.
    if has_tray {
        cx.set_quit_mode(QuitMode::Explicit);
    }
    state
}

fn main() {
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            assets::load_fonts(cx);
            if !terms::accepted() {
                open(cx, |_, cx| cx.new(|_| TermsView::new(start)));
            } else {
                let state = start(cx);
                if std::env::args().all(|a| a != "--hidden") {
                    open_window(&state, cx);
                }
            }
        });
}
