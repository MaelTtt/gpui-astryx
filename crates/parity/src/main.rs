//! Visual parity between gpui-astryx and Astryx web.
//!
//! `cargo xtask parity <Component>` drives this: the web side
//! (`tools/parity-web`) captures first, then this binary renders the same
//! cases with GPUI and compares.
//!
//! ```text
//! astryx-parity <cases.json> <out-dir> <theme:mode,...> [--case name,...]
//! ```

// A command-line tool reports on stdout.
#![allow(clippy::print_stdout)]

// GPUI's test macro expands to `gpui::` paths.
#[cfg(test)]
extern crate gpui_kit as gpui;

#[cfg(test)]
mod audit;
mod cases;
mod combos;
mod compare;
#[cfg(test)]
mod coverage;
mod fonts;
mod format;
mod render;

use std::{fs, path::Path, process::ExitCode};

use crate::format::{Capture, CaseFile};

/// Finding groups printed before the summary points to the report.
const PRINTED_GROUPS: usize = 30;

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
    let usage = "usage: astryx-parity <cases.json> <out-dir> <theme:mode,...> [--case name,...]";
    let (cases, out, combos, only) = match args.as_slice() {
        [cases, out, combos] => (cases, out, combos, None),
        [cases, out, combos, flag, only] if flag == "--case" => (cases, out, combos, Some(only)),
        _ => return Err(usage.into()),
    };
    let file: CaseFile =
        serde_json::from_str(&fs::read_to_string(cases).map_err(|e| format!("{cases}: {e}"))?)
            .map_err(|e| format!("{cases}: {e}"))?;
    let combos = combos::parse(combos)?;
    let out = Path::new(out);
    let selected: Vec<usize> = match only {
        None => (0..file.cases.len()).collect(),
        Some(names) => names
            .split(',')
            .map(|name| {
                file.cases
                    .iter()
                    .position(|c| c.name == name)
                    .ok_or_else(|| format!("{cases} has no case `{name}`"))
            })
            .collect::<Result<_, _>>()?,
    };
    let chosen: Vec<_> = selected.iter().map(|&i| file.cases[i].clone()).collect();

    render::render(&file, &selected, out, &combos)?;

    let mut results = Vec::new();
    for (theme, mode) in &combos {
        let dir = out.join(combos::stem(theme, *mode));
        let read = |name: &str| -> Result<Capture, String> {
            let path = dir.join(name);
            serde_json::from_str(
                &fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
            )
            .map_err(|e| format!("{}: {e}", path.display()))
        };
        let mut web = read("web.json")?;
        if web.cases.len() != file.cases.len() {
            return Err(format!(
                "{}: web captured {} cases, the case file has {}",
                dir.display(),
                web.cases.len(),
                file.cases.len()
            ));
        }
        // A web capture from an older case file can have the same count.
        if let Some((w, c)) = web
            .cases
            .iter()
            .zip(&file.cases)
            .find(|(w, c)| w.name != c.name)
        {
            return Err(format!(
                "{}: web captured case `{}` where the case file has `{}`; recapture with --fresh",
                dir.display(),
                w.name,
                c.name
            ));
        }
        let mut all: Vec<_> = web.cases.drain(..).map(Some).collect();
        web.cases = selected.iter().filter_map(|&i| all[i].take()).collect();
        results.extend(compare::compare(&chosen, &web, &read("gpui.json")?, &dir)?);
    }
    compare::write_summary(out, &file.component, &results)?;

    let failed: Vec<_> = results.iter().filter(|r| !r.pass).collect();
    let groups = compare::grouped(&results);
    for g in groups.iter().take(PRINTED_GROUPS) {
        println!("{g}");
    }
    if groups.len() > PRINTED_GROUPS {
        println!(
            "... {} more kinds of finding",
            groups.len() - PRINTED_GROUPS
        );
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
