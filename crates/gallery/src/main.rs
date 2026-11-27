//! The gpui-astryx gallery: every component in every bundled theme.
//!
//! `cargo run` (the gallery is the default member), optionally with
//! `-- --theme <name> --mode <light|dark>`. `cargo xtask shot` saves
//! screenshots of it without a display.

use gallery::Gallery;
use gpui_astryx::{
    tokens::{Mode, themes},
    *,
};
fn main() {
    let mut args = std::env::args().skip(1);
    let mut theme = None;
    let mut mode = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--theme" => theme = args.next(),
            "--mode" => mode = args.next(),
            _ => {}
        }
    }

    gpui_astryx::application().run(move |cx| {
        gpui_astryx::init(cx);
        if let Some(name) = theme {
            match themes::by_name(&name) {
                Some(theme) => Theme::set_theme(theme, cx),
                None => eprintln!("unknown theme {name:?}; bundled themes: {}", theme_names()),
            }
        }
        match mode.as_deref() {
            Some("light") => Theme::set_mode(Mode::Light, cx),
            Some("dark") => Theme::set_mode(Mode::Dark, cx),
            Some(other) => eprintln!("unknown mode {other:?}; use light or dark"),
            None => {}
        }

        let bounds = Bounds::centered(None, size(px(1180.0), px(860.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("gpui-astryx gallery".into()),
                ..Default::default()
            }),
            app_id: Some("gpui-astryx-gallery".into()),
            ..Default::default()
        };
        gpui_astryx::open_window(options, cx, |_, cx| cx.new(|_| Gallery::new()))
            .expect("failed to open the gallery window");
        cx.activate(true);
    });
}

fn theme_names() -> String {
    themes::ALL
        .iter()
        .map(|t| t.name)
        .collect::<Vec<_>>()
        .join(", ")
}
