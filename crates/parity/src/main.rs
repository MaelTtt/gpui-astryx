//! Visual parity between gpui-astryx and Astryx web.
//!
//! `cargo xtask parity <Component>` drives this: the web side
//! (`tools/parity-web`) captures first, then this binary renders the same
//! cases with GPUI and compares.
//!
//! ```text
//! astryx-parity <cases.json> <out-dir> <theme:mode,...>
//! ```

// A command-line tool reports on stdout.
#![allow(clippy::print_stdout)]

mod cases;
mod compare;
mod fonts;
mod format;
mod render;

use std::{fs, path::Path, process::ExitCode};

use gpui_astryx::tokens::Mode;

use crate::format::{Capture, CaseFile};

/// Findings printed before the summary points to the report.
const PRINTED_FINDINGS: usize = 40;

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [cases, out, combos] = args.as_slice() else {
        return Err("usage: astryx-parity <cases.json> <out-dir> <theme:mode,...>".into());
    };
    let file: CaseFile =
        serde_json::from_str(&fs::read_to_string(cases).map_err(|e| format!("{cases}: {e}"))?)
            .map_err(|e| format!("{cases}: {e}"))?;
    let combos = combos
        .split(',')
        .map(|combo| {
            let (theme, mode) = combo.split_once(':').ok_or("combos are theme:mode")?;
            let mode = match mode {
                "light" => Mode::Light,
                "dark" => Mode::Dark,
                other => return Err(format!("unknown mode `{other}`")),
            };
            Ok((theme.to_owned(), mode))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let out = Path::new(out);

    render::render(&file, out, &combos)?;

    let mut results = Vec::new();
    for (theme, mode) in &combos {
        let dir = out.join(format!("{theme}-{}", render::mode_name(*mode)));
        let read = |name: &str| -> Result<Capture, String> {
            let path = dir.join(name);
            serde_json::from_str(
                &fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
            )
            .map_err(|e| format!("{}: {e}", path.display()))
        };
        results.extend(compare::compare(
            &file.cases,
            &read("web.json")?,
            &read("gpui.json")?,
            &dir,
        )?);
    }
    compare::write_summary(out, &file.component, &results)?;

    let failed: Vec<_> = results.iter().filter(|r| !r.pass).collect();
    let mut printed = 0;
    for r in &failed {
        for finding in &r.findings {
            if printed < PRINTED_FINDINGS {
                println!("{} {}-{}: {finding}", r.case, r.theme, r.mode);
            }
            printed += 1;
        }
    }
    if printed > PRINTED_FINDINGS {
        println!("... {} more findings", printed - PRINTED_FINDINGS);
    }
    let pass = failed.is_empty();
    println!(
        "parity {}: {} ({} of {} case captures match; report {})",
        file.component,
        if pass { "PASS" } else { "FAIL" },
        results.len() - failed.len(),
        results.len(),
        out.join("report.md").display()
    );
    Ok(pass)
}
