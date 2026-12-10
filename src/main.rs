mod assets;
mod backend;
mod profiles;
mod theme;
mod ui;

use assets::AppAssets;
use gpui_kit::component::{ThemeMode, TitleBar};
use gpui_kit::{
    AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions, px, size,
};
use ui::Dashboard;

fn main() {
    gpui_kit::application().with_assets(AppAssets).run(|cx| {
        gpui_kit::init(cx);
        theme::apply_theme(ThemeMode::Dark, cx);

        let bounds = Bounds::centered(None, size(px(980.), px(680.)), cx);
        gpui_kit::open_window(
            WindowOptions {
                app_id: Some(env!("CARGO_PKG_NAME").into()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(780.), px(540.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("网络命名空间代理".into()),
                    ..TitleBar::title_bar_options()
                }),
                window_decorations: Some(WindowDecorations::Client),
                ..TitleBar::window_options()
            },
            cx,
            |window, cx| cx.new(|cx| Dashboard::new(window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
