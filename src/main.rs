mod assets;
mod icon;
mod input;
mod motion;
mod setup;
mod speedtest;
mod state;
mod theme;
mod tray;
mod view;
mod warp;

use gpui::{
    App, Bounds, Entity, QuitMode, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px,
    size,
};
use state::WarpState;
use tray::TrayCommand;
use view::MainView;

fn open_window(state: &Entity<WarpState>, cx: &mut App) {
    let activated = cx.windows().into_iter().any(|w| {
        w.update(cx, |_, window, _| window.activate_window())
            .is_ok()
    });
    if activated {
        return;
    }
    let state = state.clone();
    let bounds = Bounds::centered(None, MainView::size_for(MainView::initial_page()), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Rat WARP".into()),
                ..Default::default()
            }),
            app_id: Some(env!("CARGO_PKG_NAME").into()),
            window_min_size: Some(size(px(380.), px(440.))),
            icon: Some(icon::window_icon()),
            ..Default::default()
        },
        |_, cx| cx.new(|cx| MainView::new(state, cx)),
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            assets::load_fonts(cx);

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
                            TrayCommand::Toggle => state.update(cx, |s, cx| s.toggle(cx)),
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

            if std::env::args().all(|a| a != "--hidden") {
                open_window(&state, cx);
            }
        });
}
