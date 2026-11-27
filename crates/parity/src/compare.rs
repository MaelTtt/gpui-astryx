//! Compares the two captures case by case. Every difference beyond a
//! tolerance is a finding, named with both values; a case passes only with
//! no findings and no unmeasured paint.

use std::{fmt::Write as _, fs, path::Path};

use image::{Rgba, RgbaImage};
use serde::Serialize;

use crate::format::{Capture, CasePaint, Ink, PaintBox, PaintShadow, parse_hex};

/// How far two values may differ and still be the same paint. Layout and
/// color are exact up to float and 8-bit rounding; glyph ink allows a pixel
/// because each rasterizer rounds glyph bitmaps outward differently.
pub(crate) struct Tolerance {
    pub geometry: f32,
    pub radius: f32,
    pub border: f32,
    pub color: u8,
    pub glyph: f32,
    pub blur: f32,
    /// A screenshot pixel differs when a channel differs by more than this.
    pub pixel: u8,
}

pub(crate) const TOLERANCE: Tolerance = Tolerance {
    geometry: 0.5,
    radius: 0.5,
    border: 0.25,
    color: 2,
    glyph: 0.75,
    blur: 0.5,
    pixel: 32,
};

#[derive(Debug, Serialize)]
pub(crate) struct CaseResult {
    pub theme: String,
    pub mode: String,
    pub case: String,
    pub pass: bool,
    pub findings: Vec<String>,
    /// Accepted platform differences, listed so they stay visible.
    pub notes: Vec<String>,
    /// Share of screenshot pixels that differ noticeably (information only:
    /// text antialiasing differs between renderers).
    pub pixel_mismatch: f32,
    pub diff_image: String,
}

pub(crate) fn compare(
    web: &Capture,
    gpui: &Capture,
    dir: &Path,
) -> Result<Vec<CaseResult>, String> {
    if web.cases.len() != gpui.cases.len() {
        return Err(format!(
            "web captured {} cases, GPUI {}",
            web.cases.len(),
            gpui.cases.len()
        ));
    }
    let mut results = Vec::new();
    for (i, (w, g)) in web.cases.iter().zip(&gpui.cases).enumerate() {
        let mut findings = Vec::new();
        let mut notes = Vec::new();
        compare_case(w, g, &mut findings, &mut notes);
        let diff_image = format!("diff-{i}.png");
        let pixel_mismatch = pixel_diff(
            &dir.join(&w.shot),
            &dir.join(&g.shot),
            &dir.join(&diff_image),
        )?;
        results.push(CaseResult {
            theme: web.theme.clone(),
            mode: web.mode.clone(),
            case: w.name.clone(),
            pass: findings.is_empty(),
            findings,
            notes,
            pixel_mismatch,
            diff_image: dir.join(diff_image).display().to_string(),
        });
    }
    Ok(results)
}

fn compare_case(w: &CasePaint, g: &CasePaint, findings: &mut Vec<String>, notes: &mut Vec<String>) {
    for warning in &w.warnings {
        findings.push(format!("web: {warning}"));
    }
    for warning in &g.warnings {
        findings.push(format!("gpui: {warning}"));
    }
    let has_text = !w.ink.is_empty();
    width(
        findings,
        notes,
        "size width",
        w.size[0],
        g.size[0],
        has_text,
    );
    num(
        findings,
        "size height",
        w.size[1],
        g.size[1],
        TOLERANCE.geometry,
    );

    let pairs = match_by(&w.boxes, &g.boxes, |b| b.rect);
    for (wi, gi) in &pairs.matched {
        compare_box(findings, notes, &w.boxes[*wi], &g.boxes[*gi], has_text);
    }
    for wi in &pairs.web_only {
        findings.push(format!(
            "missing in GPUI: box {}",
            describe_box(&w.boxes[*wi])
        ));
    }
    for gi in &pairs.gpui_only {
        findings.push(format!(
            "extra in GPUI: box {}",
            describe_box(&g.boxes[*gi])
        ));
    }

    let pairs = match_by(&w.shadows, &g.shadows, |s| s.cast);
    for (wi, gi) in &pairs.matched {
        compare_shadow(findings, notes, &w.shadows[*wi], &g.shadows[*gi]);
    }
    for wi in &pairs.web_only {
        findings.push(format!(
            "missing in GPUI: shadow {}",
            describe_shadow(&w.shadows[*wi])
        ));
    }
    for gi in &pairs.gpui_only {
        findings.push(format!(
            "extra in GPUI: shadow {}",
            describe_shadow(&g.shadows[*gi])
        ));
    }

    // Glyph positions only mean something when both draw the same faces.
    if !w.fonts.is_empty() && !g.fonts.is_empty() && !w.fonts.keys().eq(g.fonts.keys()) {
        findings.push(format!(
            "fonts: web {:?}, gpui {:?}",
            w.fonts.keys().collect::<Vec<_>>(),
            g.fonts.keys().collect::<Vec<_>>()
        ));
    }

    // With one font, every GPUI glyph has its metrics.
    let metrics = match g.font_metrics.values().collect::<Vec<_>>().as_slice() {
        [only] => Some(**only),
        _ => None,
    };
    compare_ink(findings, notes, &w.ink, &g.ink, metrics);
}

fn num(findings: &mut Vec<String>, what: &str, web: f32, gpui: f32, tolerance: f32) {
    if (web - gpui).abs() > tolerance + 1e-3 {
        findings.push(format!(
            "{what}: web {web}, gpui {gpui} ({:+.2})",
            gpui - web
        ));
    }
}

/// GPUI's text element rounds its width up to a whole pixel
/// (`elements/text.rs` in gpui-pre), so anything sized by text can be up to
/// a pixel wider than in a browser. Nothing in a port can change that.
fn width(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    what: &str,
    web: f32,
    gpui: f32,
    has_text: bool,
) {
    let wider = gpui - web;
    if has_text && wider > TOLERANCE.geometry && wider < 1.0 + 1e-3 {
        notes.push(format!(
            "{what}: web {web}, gpui {gpui} (GPUI rounds text width up to a whole pixel)"
        ));
    } else {
        num(findings, what, web, gpui, TOLERANCE.geometry);
    }
}

fn rect4(findings: &mut Vec<String>, what: &str, web: [f32; 4], gpui: [f32; 4], tolerance: f32) {
    for (k, name) in ["x", "y", "width", "height"].iter().enumerate() {
        num(
            findings,
            &format!("{what} {name}"),
            web[k],
            gpui[k],
            tolerance,
        );
    }
}

fn color(findings: &mut Vec<String>, what: &str, web: Option<&str>, gpui: Option<&str>) {
    // Channels compare premultiplied: what a color adds to the page. A faint
    // overlay's channels can differ a lot without a visible difference.
    let premultiplied = |c: [u8; 4]| {
        let a = f32::from(c[3]) / 255.0;
        [
            f32::from(c[0]) * a,
            f32::from(c[1]) * a,
            f32::from(c[2]) * a,
            f32::from(c[3]),
        ]
    };
    let same = match (web.and_then(parse_hex), gpui.and_then(parse_hex)) {
        (None, None) => true,
        (Some(a), Some(b)) => premultiplied(a)
            .iter()
            .zip(premultiplied(b))
            .all(|(x, y)| (x - y).abs() <= f32::from(TOLERANCE.color) + 0.5),
        _ => false,
    };
    if !same {
        findings.push(format!(
            "{what}: web {}, gpui {}",
            web.unwrap_or("none"),
            gpui.unwrap_or("none")
        ));
    }
}

fn compare_box(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    w: &PaintBox,
    g: &PaintBox,
    has_text: bool,
) {
    let what = format!("box {}", w.what);
    num(
        findings,
        &format!("{what} x"),
        w.rect[0],
        g.rect[0],
        TOLERANCE.geometry,
    );
    num(
        findings,
        &format!("{what} y"),
        w.rect[1],
        g.rect[1],
        TOLERANCE.geometry,
    );
    width(
        findings,
        notes,
        &format!("{what} width"),
        w.rect[2],
        g.rect[2],
        has_text,
    );
    num(
        findings,
        &format!("{what} height"),
        w.rect[3],
        g.rect[3],
        TOLERANCE.geometry,
    );
    color(
        findings,
        &format!("{what} background"),
        w.background.as_deref(),
        g.background.as_deref(),
    );
    if w.gradient.is_some() || g.gradient.is_some() {
        findings.push(format!(
            "{what} gradient: web {}, gpui {} (gradients are compared by eye; see the diff image)",
            w.gradient.as_deref().unwrap_or("none"),
            g.gradient.as_deref().unwrap_or("none")
        ));
    }
    for (k, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
        num(
            findings,
            &format!("{what} border-{side} width"),
            w.border[k],
            g.border[k],
            TOLERANCE.border,
        );
    }
    if w.border.iter().chain(&g.border).any(|v| *v > 0.0) {
        color(
            findings,
            &format!("{what} border color"),
            w.border_color.as_deref(),
            g.border_color.as_deref(),
        );
    }
    for (k, corner) in ["top-left", "top-right", "bottom-right", "bottom-left"]
        .iter()
        .enumerate()
    {
        num(
            findings,
            &format!("{what} {corner} radius"),
            w.radii[k],
            g.radii[k],
            TOLERANCE.radius,
        );
    }
}

fn compare_shadow(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    w: &PaintShadow,
    g: &PaintShadow,
) {
    let what = format!("shadow {}", w.what);
    rect4(
        findings,
        &format!("{what} cast shape"),
        w.cast,
        g.cast,
        TOLERANCE.geometry,
    );
    num(
        findings,
        &format!("{what} blur"),
        w.blur,
        g.blur,
        TOLERANCE.blur,
    );
    color(
        findings,
        &format!("{what} color"),
        Some(&w.color),
        Some(&g.color),
    );
    if w.inset != g.inset {
        findings.push(format!("{what} inset: web {}, gpui {}", w.inset, g.inset));
    }
    let close = |a: [f32; 4], b: [f32; 4]| {
        a.iter()
            .zip(b)
            .all(|(x, y)| (x - y).abs() <= TOLERANCE.radius)
    };
    if !close(w.radii, g.radii) {
        match w.element_radii {
            // GPUI draws a spread shadow with the box's radii; CSS grows or
            // shrinks them by the spread. Nothing in a port can change that.
            Some(element) if close(element, g.radii) => notes.push(format!(
                "{what}: GPUI keeps the box radii {:?} where CSS uses {:?} (GPUI does not adjust radii by spread)",
                g.radii, w.radii
            )),
            _ => findings.push(format!("{what} radii: web {:?}, gpui {:?}", w.radii, g.radii)),
        }
    }
}

/// Reading order: lines top to bottom, then left to right. Glyphs whose
/// vertical extents overlap a line's belong to it.
fn reading_order(ink: &[Ink]) -> Vec<&Ink> {
    let mut by_top: Vec<&Ink> = ink.iter().collect();
    by_top.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
    let mut lines: Vec<(f32, Vec<&Ink>)> = Vec::new();
    for glyph in by_top {
        let (top, bottom) = (glyph.rect[1], glyph.rect[1] + glyph.rect[3]);
        match lines.last_mut() {
            Some((line_bottom, glyphs)) if top < *line_bottom - 1.0 => {
                *line_bottom = line_bottom.max(bottom);
                glyphs.push(glyph);
            }
            _ => lines.push((bottom, vec![glyph])),
        }
    }
    lines
        .into_iter()
        .flat_map(|(_, mut glyphs)| {
            glyphs.sort_by(|a, b| a.rect[0].total_cmp(&b.rect[0]));
            glyphs
        })
        .collect()
}

/// How far below GPUI's baseline Chrome puts a glyph's baseline.
///
/// Both centre the font's ascent and descent in the line height. Chrome
/// rounds the ascent and descent to whole pixels (on Linux it also moves a
/// pixel from ascent to descent when the descent rounds down) and gives the
/// rounded-down half of the leading to the top; GPUI uses the font's exact
/// metrics (`text_system/line.rs` in gpui-pre). Chrome also truncates the
/// line height to its 1/64px layout unit, so a theme's `1.3333` leading on
/// 27px gives a 35.984px line, not 36px. The web capture measures Chrome's
/// values, so nothing here is guessed.
fn baseline_shift(web: &Ink, metrics: Option<[f32; 2]>) -> Option<f32> {
    let line = web.text?;
    let height = (line.line_height? * 64.0 + 1e-3).floor() / 64.0;
    let [ascent, descent] = metrics?.map(|per_em| per_em * line.size);
    let chrome = ((height - line.ascent - line.descent) / 2.0).floor() + line.ascent;
    let gpui = (height - ascent - descent) / 2.0 + ascent;
    Some(chrome - gpui)
}

fn compare_ink(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    web: &[Ink],
    gpui: &[Ink],
    metrics: Option<[f32; 2]>,
) {
    let (w, g) = (reading_order(web), reading_order(gpui));
    if w.len() != g.len() {
        findings.push(format!(
            "ink count: web {} ({}), gpui {}",
            w.len(),
            w.iter()
                .map(|i| i.what.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            g.len()
        ));
        return;
    }
    let mut largest_shift = 0f32;
    for (a, b) in w.iter().zip(&g) {
        let what = &a.what;
        let shift = baseline_shift(a, metrics).unwrap_or(0.0);
        if shift.abs() > largest_shift.abs() {
            largest_shift = shift;
        }
        let edges = |r: [f32; 4]| [r[0], r[1], r[0] + r[2], r[1] + r[3]];
        let (ea, eb) = (
            edges(a.rect),
            edges([b.rect[0], b.rect[1] + shift, b.rect[2], b.rect[3]]),
        );
        for (k, edge) in ["left", "top", "right", "bottom"].iter().enumerate() {
            num(
                findings,
                &format!("{what} ink {edge}"),
                ea[k],
                eb[k],
                TOLERANCE.glyph,
            );
        }
        color(
            findings,
            &format!("{what} color"),
            Some(&a.color),
            Some(&b.color),
        );
    }
    if largest_shift.abs() >= 0.01 {
        notes.push(format!(
            "GPUI glyphs moved up to {largest_shift:+.2}px onto Chrome's baseline: Chrome rounds a font's ascent and descent to whole pixels"
        ));
    }
}

struct Pairs {
    matched: Vec<(usize, usize)>,
    web_only: Vec<usize>,
    gpui_only: Vec<usize>,
}

/// Pairs items by the closest rectangles, greedily.
fn match_by<T>(web: &[T], gpui: &[T], rect: impl Fn(&T) -> [f32; 4]) -> Pairs {
    let mut costs = Vec::new();
    for (i, a) in web.iter().enumerate() {
        for (j, b) in gpui.iter().enumerate() {
            let (ra, rb) = (rect(a), rect(b));
            let cost: f32 = ra.iter().zip(rb).map(|(x, y)| (x - y).abs()).sum();
            costs.push((cost, i, j));
        }
    }
    costs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut used_w, mut used_g) = (vec![false; web.len()], vec![false; gpui.len()]);
    let mut matched = Vec::new();
    for (_, i, j) in costs {
        if !used_w[i] && !used_g[j] {
            used_w[i] = true;
            used_g[j] = true;
            matched.push((i, j));
        }
    }
    matched.sort();
    Pairs {
        matched,
        web_only: (0..web.len()).filter(|i| !used_w[*i]).collect(),
        gpui_only: (0..gpui.len()).filter(|j| !used_g[*j]).collect(),
    }
}

fn describe_box(b: &PaintBox) -> String {
    format!(
        "{} {:?} background {} border {:?} {} radii {:?}",
        b.what,
        b.rect,
        b.background.as_deref().unwrap_or("none"),
        b.border,
        b.border_color.as_deref().unwrap_or("none"),
        b.radii
    )
}

fn describe_shadow(s: &PaintShadow) -> String {
    format!(
        "{} cast {:?} blur {} {} radii {:?}{}",
        s.what,
        s.cast,
        s.blur,
        s.color,
        s.radii,
        if s.inset { " inset" } else { "" }
    )
}

/// Writes web | GPUI | difference side by side; returns the share of pixels
/// that differ by more than the pixel tolerance.
fn pixel_diff(web: &Path, gpui: &Path, out: &Path) -> Result<f32, String> {
    let load = |p: &Path| {
        image::open(p)
            .map(|i| i.to_rgba8())
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let (a, b) = (load(web)?, load(gpui)?);
    let (w, h) = (a.width().max(b.width()), a.height().max(b.height()));
    let px = |img: &RgbaImage, x: u32, y: u32| {
        if x < img.width() && y < img.height() {
            *img.get_pixel(x, y)
        } else {
            Rgba([255, 0, 255, 255])
        }
    };
    let mut sheet = RgbaImage::new(w * 3, h);
    let mut differing = 0u32;
    for y in 0..h {
        for x in 0..w {
            let (pa, pb) = (px(&a, x, y), px(&b, x, y));
            let delta =
                pa.0.iter()
                    .zip(pb.0)
                    .map(|(p, q)| p.abs_diff(q))
                    .max()
                    .unwrap_or(0);
            if delta > TOLERANCE.pixel {
                differing += 1;
            }
            sheet.put_pixel(x, y, pa);
            sheet.put_pixel(w + x, y, pb);
            let shade = 255 - delta;
            sheet.put_pixel(2 * w + x, y, Rgba([255, shade, shade, 255]));
        }
    }
    sheet
        .save(out)
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(differing as f32 / (w * h).max(1) as f32)
}

/// A markdown report of every result.
pub(crate) fn report(component: &str, results: &[CaseResult]) -> String {
    let passed = results.iter().filter(|r| r.pass).count();
    let mut md = format!(
        "# Parity: {component}\n\n{} of {} case captures match Astryx web.\n\n",
        passed,
        results.len()
    );
    for r in results {
        let _ = writeln!(
            md,
            "## {} {}-{}: {}\n\npixel mismatch {:.1}% · `{}`\n",
            r.case,
            r.theme,
            r.mode,
            if r.pass { "PASS" } else { "FAIL" },
            r.pixel_mismatch * 100.0,
            r.diff_image
        );
        for f in &r.findings {
            let _ = writeln!(md, "- {f}");
        }
        for n in &r.notes {
            let _ = writeln!(md, "- accepted: {n}");
        }
        md.push('\n');
    }
    md
}

pub(crate) fn write_summary(
    dir: &Path,
    component: &str,
    results: &[CaseResult],
) -> Result<(), String> {
    #[derive(Serialize)]
    struct Summary<'a> {
        component: &'a str,
        pass: bool,
        results: &'a [CaseResult],
    }
    let summary = Summary {
        component,
        pass: results.iter().all(|r| r.pass),
        results,
    };
    let json = serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?;
    fs::write(dir.join("summary.json"), json + "\n").map_err(|e| e.to_string())?;
    fs::write(dir.join("report.md"), report(component, results)).map_err(|e| e.to_string())
}
