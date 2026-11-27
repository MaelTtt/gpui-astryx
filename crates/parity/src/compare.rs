//! Compares the two captures case by case. Every difference beyond a
//! tolerance is a finding, named with both values; a case passes only with
//! no findings and no unmeasured paint.

use std::{cell::Cell, collections::BTreeMap, fmt::Write as _, fs, path::Path};

use image::{Rgba, RgbaImage};
use serde::Serialize;

use crate::{
    format::{Capture, Case, CasePaint, Ink, PaintBox, PaintShadow, parse_hex},
    render::SCALE,
};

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
    /// Differing screenshot pixels a case may have unless it declares
    /// `fuzzy`.
    pub differing_pixels: u32,
}

pub(crate) const TOLERANCE: Tolerance = Tolerance {
    geometry: 0.5,
    radius: 0.5,
    border: 0.25,
    color: 2,
    glyph: 0.75,
    blur: 0.5,
    pixel: 32,
    differing_pixels: 100,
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
    /// Screenshot pixels that differ beyond rasterizer noise (`pixel_diff`).
    pub differing_pixels: u32,
    pub diff_image: String,
}

pub(crate) fn compare(
    cases: &[Case],
    web: &Capture,
    gpui: &Capture,
    dir: &Path,
) -> Result<Vec<CaseResult>, String> {
    if web.cases.len() != gpui.cases.len() || web.cases.len() != cases.len() {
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
        let runs = TextRuns::new(&w.ink);
        compare_case(w, g, &runs, &mut findings, &mut notes);
        let diff_image = w.shot.replacen("web-", "diff-", 1);
        let glyphs = glyph_areas(w, g)
            .into_iter()
            .map(|[x, y, width, height]| {
                [x, y, x + width, y + height].map(|v| (v + web.margin) * SCALE)
            })
            .collect::<Vec<_>>();
        // Edges that text rounding moved get the same allowance in the
        // screenshots.
        let shift_x = SHIFT.max((runs.accepted.get() * SCALE).ceil() as i64);
        let diff = pixel_diff(
            &dir.join(&w.shot),
            &dir.join(&g.shot),
            &dir.join(&diff_image),
            &glyphs,
            shift_x,
        )?;
        let allowed = cases[i]
            .fuzzy
            .as_ref()
            .map_or(TOLERANCE.differing_pixels, |f| f.pixels);
        if diff.pixels > allowed {
            findings.push(format!(
                "pixels: {} screenshot pixels differ by up to {} (allowed {allowed}); see the diff image",
                diff.pixels, diff.max_delta
            ));
        } else if let Some(fuzzy) = &cases[i].fuzzy {
            notes.push(format!(
                "{} screenshot pixels differ, within the case's declared {}: {}",
                diff.pixels, fuzzy.pixels, fuzzy.reason
            ));
        }
        results.push(CaseResult {
            theme: web.theme.clone(),
            mode: web.mode.clone(),
            case: w.name.clone(),
            pass: findings.is_empty(),
            findings,
            notes,
            differing_pixels: diff.pixels,
            diff_image: dir.join(diff_image).display().to_string(),
        });
    }
    Ok(results)
}

fn compare_case(
    w: &CasePaint,
    g: &CasePaint,
    runs: &TextRuns,
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
) {
    for warning in &w.warnings {
        findings.push(format!("web: {warning}"));
    }
    for warning in &g.warnings {
        findings.push(format!("gpui: {warning}"));
    }
    runs.check(
        findings,
        notes,
        "size width",
        w.size[0],
        g.size[0],
        TOLERANCE.geometry,
        runs.across([0.0, 0.0, w.size[0], w.size[1]]),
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
        compare_box(findings, notes, runs, &w.boxes[*wi], &g.boxes[*gi]);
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
    compare_ink(findings, notes, runs, &w.ink, &g.ink, metrics);
}

fn num(findings: &mut Vec<String>, what: &str, web: f32, gpui: f32, tolerance: f32) {
    if (web - gpui).abs() > tolerance + 1e-3 {
        findings.push(format!(
            "{what}: web {web}, gpui {gpui} ({:+.2})",
            gpui - web
        ));
    }
}

const TEXT_WIDTH_NOTE: &str = "GPUI rounds each text element's width up to a whole pixel";

/// Where the web side's text elements are, for the allowance GPUI's text
/// rounding needs. GPUI's text element rounds its width up to a whole pixel
/// (`elements/text.rs` in gpui-pre), so each text element can be up to a
/// pixel wider than in a browser, and what follows it on its row moves right
/// by as much. Nothing in a port can change that.
struct TextRuns {
    /// Each text element's ink bounds, with its run id.
    runs: Vec<(u32, [f32; 4])>,
    /// The largest rightward move accepted so far, in CSS pixels.
    accepted: Cell<f32>,
}

impl TextRuns {
    fn new(ink: &[Ink]) -> Self {
        let mut runs = BTreeMap::<u32, [f32; 4]>::new();
        for ink in ink {
            let Some(text) = ink.text else { continue };
            let [x, y, w, h] = ink.rect;
            runs.entry(text.run)
                .and_modify(|r| {
                    let (right, bottom) = ((r[0] + r[2]).max(x + w), (r[1] + r[3]).max(y + h));
                    r[0] = r[0].min(x);
                    r[1] = r[1].min(y);
                    r[2] = right - r[0];
                    r[3] = bottom - r[1];
                })
                .or_insert(ink.rect);
        }
        Self {
            runs: runs.into_iter().collect(),
            accepted: Cell::new(0.0),
        }
    }

    fn overlaps_rows(run: [f32; 4], top: f32, bottom: f32) -> bool {
        run[1] < bottom && top < run[1] + run[3]
    }

    /// Text elements wholly left of `x` on the rows from `top` to `bottom`,
    /// other than `own`: each moves what starts at `x` by up to a pixel.
    fn before(&self, x: f32, top: f32, bottom: f32, own: Option<u32>) -> f32 {
        // Ink can overhang its element's advance a little.
        const OVERHANG: f32 = 1.0;
        self.runs
            .iter()
            .filter(|(id, r)| {
                Some(*id) != own
                    && r[0] + r[2] <= x + OVERHANG
                    && Self::overlaps_rows(*r, top, bottom)
            })
            .count() as f32
    }

    /// The most text elements side by side within `rect`: each can widen it
    /// by up to a pixel.
    fn across(&self, rect: [f32; 4]) -> f32 {
        const EDGE: f32 = 1.0;
        let inside: Vec<[f32; 4]> = self
            .runs
            .iter()
            .map(|(_, r)| *r)
            .filter(|r| r[0] >= rect[0] - EDGE && r[0] + r[2] <= rect[0] + rect[2] + EDGE)
            .filter(|r| Self::overlaps_rows(*r, rect[1], rect[1] + rect[3]))
            .collect();
        inside
            .iter()
            .map(|r| {
                inside
                    .iter()
                    .filter(|o| Self::overlaps_rows(**o, r[1], r[1] + r[3]))
                    .count()
            })
            .max()
            .unwrap_or(0) as f32
    }

    /// Compares a left edge or width that GPUI's text rounding can push right
    /// (or widen) by up to `allowance` pixels beyond `tolerance`.
    #[allow(clippy::too_many_arguments)]
    fn check(
        &self,
        findings: &mut Vec<String>,
        notes: &mut Vec<String>,
        what: &str,
        web: f32,
        gpui: f32,
        tolerance: f32,
        allowance: f32,
    ) {
        let moved = gpui - web;
        if allowance > 0.0
            && moved > tolerance + 1e-3
            && moved <= tolerance.max(0.0) + allowance + 1e-3
        {
            self.accepted.set(self.accepted.get().max(moved));
            notes.push(format!(
                "{what}: web {web}, gpui {gpui} ({TEXT_WIDTH_NOTE}; {allowance} on its row)"
            ));
        } else {
            num(findings, what, web, gpui, tolerance);
        }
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

/// A box faded with `opacity` paints its border over its own background and
/// then fades both together. This returns that border blended over the
/// background and faded, as a hex color.
fn group_border(border: Option<&str>, background: Option<&str>, opacity: f32) -> Option<String> {
    let (b, f) = (parse_hex(border?)?, parse_hex(background?)?);
    let alpha = |c: [u8; 4]| f32::from(c[3]) / 255.0 / opacity;
    let (ba, fa) = (alpha(b), alpha(f));
    let out = ba + fa * (1.0 - ba);
    if out <= 0.0 {
        return None;
    }
    let ch =
        |k: usize| ((f32::from(b[k]) * ba + f32::from(f[k]) * fa * (1.0 - ba)) / out).round() as u8;
    let a = (out * opacity * 255.0).round() as u8;
    Some(format!("#{:02X}{:02X}{:02X}{a:02X}", ch(0), ch(1), ch(2)))
}

fn compare_box(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    runs: &TextRuns,
    w: &PaintBox,
    g: &PaintBox,
) {
    let what = format!("box {}", w.what);
    let [x, y, width, height] = w.rect;
    runs.check(
        findings,
        notes,
        &format!("{what} x"),
        x,
        g.rect[0],
        TOLERANCE.geometry,
        runs.before(x, y, y + height, None),
    );
    num(
        findings,
        &format!("{what} y"),
        w.rect[1],
        g.rect[1],
        TOLERANCE.geometry,
    );
    runs.check(
        findings,
        notes,
        &format!("{what} width"),
        width,
        g.rect[2],
        TOLERANCE.geometry,
        runs.across(w.rect),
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
        let blended = w
            .opacity
            .and_then(|o| group_border(w.border_color.as_deref(), w.background.as_deref(), o));
        let mut found = Vec::new();
        color(
            &mut found,
            &format!("{what} border color"),
            w.border_color.as_deref(),
            g.border_color.as_deref(),
        );
        let mut still = Vec::new();
        if !found.is_empty() && blended.is_some() {
            color(
                &mut still,
                "",
                blended.as_deref(),
                g.border_color.as_deref(),
            );
            if still.is_empty() {
                notes.push(format!(
                    "{what} border color: web {} over its background, gpui {} (GPUI fades each quad on its own, so a faded box paints its border pre-blended)",
                    w.border_color.as_deref().unwrap_or("none"),
                    g.border_color.as_deref().unwrap_or("none"),
                ));
                found.clear();
            }
        }
        findings.extend(found);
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

/// Reading order: text lines top to bottom, each left to right, then icons
/// and images the same way. Glyphs whose vertical extents overlap a line's
/// belong to it. Lines come from glyphs alone: an icon beside a line would
/// stretch it, and a glyph near the stretched edge (an underscore) could
/// then fall on either side of it on the two sides.
fn reading_order(ink: &[Ink]) -> Vec<&Ink> {
    let (glyphs, shapes): (Vec<&Ink>, Vec<&Ink>) = ink.iter().partition(|i| i.is_glyph());
    let mut order = lines(glyphs);
    order.extend(lines(shapes));
    order
}

fn lines(ink: Vec<&Ink>) -> Vec<&Ink> {
    let mut by_top = ink;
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
    runs: &TextRuns,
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
        let [x, y, _, height] = a.rect;
        let before = runs.before(x, y, y + height, a.text.map(|t| t.run));
        for (k, edge) in ["left", "top", "right", "bottom"].iter().enumerate() {
            let what = format!("{what} ink {edge}");
            if k % 2 == 0 {
                runs.check(
                    findings,
                    notes,
                    &what,
                    ea[k],
                    eb[k],
                    TOLERANCE.glyph,
                    before,
                );
            } else {
                num(findings, &what, ea[k], eb[k], TOLERANCE.glyph);
            }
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

/// Where glyphs are drawn, on either side, grown by a CSS pixel for their
/// antialiasing: each web glyph and the GPUI ink paired with it. Two text
/// rasterizers never agree pixel for pixel, so glyphs are compared by their
/// measured ink and color instead, and the screenshot comparison skips them.
fn glyph_areas(w: &CasePaint, g: &CasePaint) -> Vec<[f32; 4]> {
    let (web, gpui) = (reading_order(&w.ink), reading_order(&g.ink));
    let paired = web.len() == gpui.len();
    let mut areas = Vec::new();
    for (k, ink) in web.iter().enumerate() {
        if ink.text.is_none() {
            continue;
        }
        areas.push(ink.rect);
        if paired {
            areas.push(gpui[k].rect);
        }
    }
    areas
        .into_iter()
        .map(|[x, y, width, height]| [x - 1.0, y - 1.0, width + 2.0, height + 2.0])
        .collect()
}

/// How two screenshots differ once rasterizer noise is set aside.
pub(crate) struct PixelDiff {
    /// Screenshot pixels with no close match within `SHIFT` pixels in the
    /// other screenshot, in either direction.
    pub pixels: u32,
    /// The largest channel difference among those pixels.
    pub max_delta: u8,
}

/// How far, in screenshot pixels, a pixel may move and still match: half a
/// CSS pixel at the screenshots' 2x. Two rasterizers place antialiased edges
/// and glyph stems a fraction of a pixel apart; anything missing, extra,
/// recolored or moved further still differs.
const SHIFT: i64 = 1;

/// Writes web | GPUI | difference side by side; the difference shows the
/// pixels `PixelDiff` counts in red and the skipped `glyphs` (left, top,
/// right, bottom in screenshot pixels) in gray.
fn pixel_diff(
    web: &Path,
    gpui: &Path,
    out: &Path,
    glyphs: &[[f32; 4]],
    shift_x: i64,
) -> Result<PixelDiff, String> {
    let load = |p: &Path| {
        image::open(p)
            .map(|i| i.to_rgba8())
            .map_err(|e| format!("{}: {e}", p.display()))
    };
    let (a, b) = (load(web)?, load(gpui)?);
    let (w, h) = (a.width().max(b.width()), a.height().max(b.height()));
    // Outside a smaller screenshot, a color no component paints.
    let px = |img: &RgbaImage, x: i64, y: i64| {
        let inside = x >= 0 && y >= 0 && x < i64::from(img.width()) && y < i64::from(img.height());
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "checked"
        )]
        if inside {
            *img.get_pixel(x as u32, y as u32)
        } else {
            Rgba([255, 0, 255, 255])
        }
    };
    let delta = |p: Rgba<u8>, q: Rgba<u8>| {
        p.0.iter()
            .zip(q.0)
            .map(|(p, q)| p.abs_diff(q))
            .max()
            .unwrap_or(0)
    };
    // The closest any pixel near (x, y) in `other` comes to `p`.
    let nearest = |p: Rgba<u8>, other: &RgbaImage, x: i64, y: i64| {
        let mut best = u8::MAX;
        for dy in -SHIFT..=SHIFT {
            for dx in -shift_x..=shift_x {
                best = best.min(delta(p, px(other, x + dx, y + dy)));
            }
        }
        best
    };
    let mut sheet = RgbaImage::new(w * 3, h);
    let mut diff = PixelDiff {
        pixels: 0,
        max_delta: 0,
    };
    for y in 0..i64::from(h) {
        for x in 0..i64::from(w) {
            let (pa, pb) = (px(&a, x, y), px(&b, x, y));
            #[expect(clippy::cast_precision_loss, reason = "screenshot sizes")]
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let skipped = glyphs
                .iter()
                .any(|[l, t, r, b]| cx >= *l && cx < *r && cy >= *t && cy < *b);
            let worst = if skipped {
                0
            } else {
                nearest(pa, &b, x, y).max(nearest(pb, &a, x, y))
            };
            let differs = worst > TOLERANCE.pixel;
            if differs {
                diff.pixels += 1;
                diff.max_delta = diff.max_delta.max(worst);
            }
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "within the sheet"
            )]
            let (sx, sy) = (x as u32, y as u32);
            sheet.put_pixel(sx, sy, pa);
            sheet.put_pixel(w + sx, sy, pb);
            let shown = match (differs, skipped) {
                (true, _) => Rgba([255, 255 - worst, 255 - worst, 255]),
                (false, true) => Rgba([228, 228, 228, 255]),
                (false, false) => Rgba([255, 255, 255, 255]),
            };
            sheet.put_pixel(2 * w + sx, sy, shown);
        }
    }
    sheet
        .save(out)
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(diff)
}

/// Failing findings grouped by case and kind (the text before the first
/// `: `), most widespread first, each with one example and where it shows.
pub(crate) fn grouped(results: &[CaseResult]) -> Vec<String> {
    let mut groups: Vec<(&str, &str, &str, Vec<String>)> = Vec::new();
    for r in results.iter().filter(|r| !r.pass) {
        for f in &r.findings {
            let (kind, example) = f.split_once(": ").unwrap_or((f, ""));
            let at = format!("{}-{}", r.theme, r.mode);
            match groups
                .iter_mut()
                .find(|(case, k, _, _)| *case == r.case && *k == kind)
            {
                Some((_, _, _, places)) => {
                    if !places.contains(&at) {
                        places.push(at);
                    }
                }
                None => groups.push((&r.case, kind, example, vec![at])),
            }
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.3.len()));
    groups
        .into_iter()
        .map(|(case, kind, example, places)| {
            let captures = results.iter().filter(|r| r.case == case).count();
            let where_ = if places.len() == captures {
                "in every capture".to_string()
            } else {
                format!("in {} of {captures}: {}", places.len(), places.join(", "))
            };
            format!("{case} · {kind}: {example} ({where_})")
        })
        .collect()
}

/// A markdown report of every result.
pub(crate) fn report(component: &str, results: &[CaseResult]) -> String {
    let passed = results.iter().filter(|r| r.pass).count();
    let mut md = format!(
        "# Parity: {component}\n\n{} of {} case captures match Astryx web.\n\n",
        passed,
        results.len()
    );
    let groups = grouped(results);
    if !groups.is_empty() {
        md.push_str("## Failing findings, grouped\n\n");
        for g in &groups {
            let _ = writeln!(md, "- {g}");
        }
        md.push('\n');
    }
    for r in results {
        let _ = writeln!(
            md,
            "## {} {}-{}: {}\n\n{} differing pixels · `{}`\n",
            r.case,
            r.theme,
            r.mode,
            if r.pass { "PASS" } else { "FAIL" },
            r.differing_pixels,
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
