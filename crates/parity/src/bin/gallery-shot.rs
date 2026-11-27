//! Renders the gallery headless, as `cargo run` shows it, and saves one
//! screenshot per theme and mode: a way to look at every component without
//! a display. `cargo xtask shot` drives it.
//!
//! ```text
//! gallery-shot <out-dir> <theme:mode,...> [--size <width>x<height>]
//! ```

// A command-line tool reports on stdout.
#![allow(clippy::print_stdout)]

use std::{path::Path, process::ExitCode, sync::Arc};

use gpui_astryx::{
    AppContext as _, Bounds, HeadlessAppContext, Point, Theme, WindowBounds, WindowOptions, px,
    size,
    test::TestWindowExt as _,
    tokens::{Mode, themes},
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let usage = "usage: gallery-shot <out-dir> <theme:mode,...> [--size <width>x<height>]";
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, combos, window) = match args.as_slice() {
        [out, combos] => (out, combos, "1440x2000"),
        [out, combos, flag, size] if flag == "--size" => (out, combos, size.as_str()),
        _ => return Err(usage.into()),
    };
    let (width, height) = window
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
        .ok_or(usage)?;
    let out = Path::new(out);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;

    let mut cx = HeadlessAppContext::with_platform(
        gpui_astryx::platform::current_platform(true).text_system(),
        Arc::new(()),
        gpui_astryx::platform::current_headless_renderer,
    );
    cx.update(gpui_astryx::init);
    let (handle, _) = cx
        .update(|cx| {
            gpui_astryx::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Point::default(),
                        size: size(px(width), px(height)),
                    })),
                    focus: true,
                    show: false,
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| gallery::Gallery::new()),
            )
        })
        .map_err(|e| format!("could not open a headless window: {e}"))?;

    for combo in combos.split(',') {
        let (name, mode) = combo.split_once(':').ok_or("combos are theme:mode")?;
        let theme = themes::by_name(name).ok_or_else(|| format!("unknown theme `{name}`"))?;
        let mode = match mode {
            "light" => Mode::Light,
            "dark" => Mode::Dark,
            other => return Err(format!("unknown mode `{other}`")),
        };
        cx.update(|cx| {
            Theme::set_theme(theme, cx);
            Theme::set_mode(mode, cx);
        });
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .map_err(|e| e.to_string())?;
        let shot = cx
            .capture_screenshot(handle)
            .map_err(|e| format!("GPUI's offscreen renderer is unavailable: {e}"))?;
        let path = out.join(format!("gallery-{}.png", combo.replace(':', "-")));
        shot.save(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}", path.display());
    }
    Ok(())
}
