//! Compares the two captures case by case. Every difference beyond a
//! tolerance is a finding, named with both values; a case passes only with
//! no findings and no unmeasured paint.

use std::{cell::RefCell, collections::BTreeMap, fmt::Write as _, fs, path::Path};

use image::{Rgba, RgbaImage};
use serde::Serialize;

use crate::{
    format::{
        Capture, Case, CasePaint, Fuzzy, Ink, PaintBox, PaintShadow, RunWidth, painted_extent,
        parse_hex,
    },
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
    /// The largest channel difference among them.
    pub max_delta: u8,
    /// Where they lie: `[x, y, width, height]` in CSS pixels from the case's
    /// top-left corner, as a case's `fuzzy.rect`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff_bounds: Option<[f32; 4]>,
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
        let runs = TextRuns::new(&w.ink, &w.runs, &w.boxes);
        // CSS pixels from the case's corner to device pixels in its
        // screenshots, which start where the web side's does.
        let origin = w.shot_origin(web.margin);
        let to_shot = |[x, y, right, bottom]: [f32; 4]| {
            [
                x - origin[0],
                y - origin[1],
                right - origin[0],
                bottom - origin[1],
            ]
            .map(|v| v * SCALE)
        };
        let gpui_origin = g.shot_origin(gpui.margin);
        // Each origin is its side's painted extent rounded out to a whole
        // pixel, so extents a few hundredths apart can round to origins a
        // pixel apart. Only extents that differ beyond the geometry
        // tolerance mean the overlay opened somewhere else.
        let shifted = gpui_origin != origin && {
            let (we, ge) = (painted_extent(w), painted_extent(g));
            (we[0] - ge[0]).abs() <= TOLERANCE.geometry
                && (we[1] - ge[1]).abs() <= TOLERANCE.geometry
        };
        if gpui_origin != origin && !shifted {
            findings.push(format!(
                "screenshot origin: web {origin:?}, gpui {gpui_origin:?} from the case's corner"
            ));
        }
        let web_shot = load(&dir.join(&w.shot))?;
        let shown = Shown {
            shot: Some(&web_shot),
            origin,
        };
        compare_case(w, g, &runs, origin, shown, &mut findings, &mut notes);
        let diff_image = w.shot.replacen("web-", "diff-", 1);
        let mut gpui_shot = load(&dir.join(&g.shot))?;
        if shifted {
            notes.push(format!(
                "screenshot origin: web {origin:?}, gpui {gpui_origin:?}: painted extents within {} px round to different pixels; GPUI's screenshot is compared from the web side's origin",
                TOLERANCE.geometry
            ));
            gpui_shot = reframe(&gpui_shot, gpui_origin, origin, web_shot.dimensions());
        }
        // An overlay that text rounding widened (a box check above judges
        // that) reaches a pixel further right or down, which only adds a
        // margin column to GPUI's screenshot.
        let (extra_x, extra_y) = (
            i64::from(gpui_shot.width()) - i64::from(web_shot.width()),
            i64::from(gpui_shot.height()) - i64::from(web_shot.height()),
        );
        #[expect(clippy::cast_possible_truncation, reason = "a whole CSS pixel")]
        let one_pixel = SCALE as i64;
        if w.shot_origin.is_some()
            && (extra_x, extra_y) != (0, 0)
            && (0..=one_pixel).contains(&extra_x)
            && (0..=one_pixel).contains(&extra_y)
        {
            notes.push(format!(
                "screenshot size: GPUI's is {extra_x}x{extra_y} device pixels larger, as far as text rounding reaches; compared within the web side's"
            ));
            gpui_shot = reframe(&gpui_shot, origin, origin, web_shot.dimensions());
        }
        let masks = text_masks(w, g, font_metrics(g));
        text_ink(
            &mut findings,
            &mut notes,
            &runs,
            &masks,
            &web_shot,
            &gpui_shot,
            origin,
            cases[i].fuzzy.as_ref(),
        );
        let glyphs = masks
            .iter()
            .flat_map(|m| &m.areas)
            .map(|[x, y, width, height]| to_shot([*x, *y, x + width, y + height]))
            .collect::<Vec<_>>();
        // What text rounding moved may move as far in the screenshots,
        // there and nowhere else.
        let moved = runs
            .moved
            .borrow()
            .iter()
            .map(|&([x, y, width, height], by)| {
                let area = to_shot([x - 1.0, y - 1.0, x + width + by + 1.0, y + height + 1.0]);
                (area, [SHIFT.max((by * SCALE).ceil() as i64), SHIFT])
            })
            .chain(
                runs.lifted
                    .borrow()
                    .iter()
                    .map(|&([x, y, width, height], by)| {
                        let area =
                            to_shot([x - 1.0, y - 1.0, x + width + 1.0, y + height + by + 1.0]);
                        (area, [SHIFT, SHIFT.max((by * SCALE).ceil() as i64)])
                    }),
            )
            .collect::<Vec<_>>();
        let fuzzy = cases[i].fuzzy.as_ref();
        let diff = pixel_diff(
            &web_shot,
            &gpui_shot,
            &dir.join(&diff_image),
            &glyphs,
            &moved,
            fuzzy.map(|f| {
                let [x, y, width, height] = f.rect;
                to_shot([x, y, x + width, y + height])
            }),
        )?;
        judge_pixels(&diff, fuzzy, &mut findings, &mut notes);
        results.push(CaseResult {
            theme: web.theme.clone(),
            mode: web.mode.clone(),
            case: w.name.clone(),
            pass: findings.is_empty(),
            findings,
            notes,
            differing_pixels: diff.pixels,
            max_delta: diff.max_delta,
            diff_bounds: diff.bounds.map(|[l, t, r, b]| {
                #[expect(clippy::cast_precision_loss, reason = "screenshot sizes")]
                let css = |v: u32, at: f32| v as f32 / SCALE + at;
                let (l, t) = (css(l, origin[0]), css(t, origin[1]));
                [l, t, css(r, origin[0]) - l, css(b, origin[1]) - t]
            }),
            diff_image: dir.join(diff_image).display().to_string(),
        });
    }
    Ok(results)
}

/// What Chrome shows on the case's page: its screenshot, which starts at
/// `origin` (CSS pixels from the case's corner).
#[derive(Clone, Copy)]
struct Shown<'a> {
    shot: Option<&'a RgbaImage>,
    origin: [f32; 2],
}

impl Shown<'_> {
    #[cfg(test)]
    const NONE: Shown<'static> = Shown {
        shot: None,
        origin: [0.0, 0.0],
    };

    /// The screenshot's pixels within `rect` (CSS pixels on the page).
    fn pixels(&self, [x, y, width, height]: [f32; 4]) -> Vec<[u8; 4]> {
        let Some(shot) = self.shot else {
            return Vec::new();
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "device pixels, clamped to the screenshot"
        )]
        let device = |v: f32, at: f32, limit: u32, round: fn(f32) -> f32| {
            (round((v - at) * SCALE).max(0.0) as u32).min(limit)
        };
        let (left, right) = (
            device(x, self.origin[0], shot.width(), f32::floor),
            device(x + width, self.origin[0], shot.width(), f32::ceil),
        );
        let (top, bottom) = (
            device(y, self.origin[1], shot.height(), f32::floor),
            device(y + height, self.origin[1], shot.height(), f32::ceil),
        );
        (top..bottom)
            .flat_map(|py| (left..right).map(move |px| shot.get_pixel(px, py).0))
            .collect()
    }

    /// The pixel at the center of `rect`.
    fn center(&self, [x, y, width, height]: [f32; 4]) -> Option<[u8; 4]> {
        let (cx, cy) = (x + width / 2.0, y + height / 2.0);
        self.pixels([cx, cy, 0.01, 0.01]).first().copied()
    }

    /// The pixel within `rect` furthest from its most common one: where a
    /// mark drawn over a fill shows fully.
    fn strongest(&self, rect: [f32; 4]) -> Option<[u8; 4]> {
        let pixels = self.pixels(rect);
        let mut counts = BTreeMap::<[u8; 4], u32>::new();
        for p in &pixels {
            *counts.entry(*p).or_default() += 1;
        }
        let (common, _) = counts.into_iter().max_by_key(|&(p, n)| (n, p))?;
        let distance = |p: &[u8; 4]| (0..3).map(|k| p[k].abs_diff(common[k])).max().unwrap_or(0);
        pixels.into_iter().max_by_key(distance)
    }
}

/// Whether `gpui`, an opaque color, is `seen` within tolerance: what GPUI
/// paints for a mark inside a group Chrome fades as one.
fn paints_what_chrome_shows(gpui: Option<&str>, seen: Option<[u8; 4]>) -> bool {
    let opaque = gpui.and_then(parse_hex).filter(|c| c[3] == 255);
    matches!((opaque, seen), (Some(g), Some(s)) if (0..3).all(|k| g[k].abs_diff(s[k]) <= TOLERANCE.color))
}
fn compare_case(
    w: &CasePaint,
    g: &CasePaint,
    runs: &TextRuns,
    origin: [f32; 2],
    shown: Shown<'_>,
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
        [0.0, runs.across([0.0, 0.0, w.size[0], w.size[1]])],
        // A wider case is a wider screenshot: its extra columns at the right.
        Some([
            w.size[0] - origin[0],
            origin[1],
            0.0,
            w.size[1] - 2.0 * origin[1],
        ]),
    );
    num(
        findings,
        "size height",
        w.size[1],
        g.size[1],
        TOLERANCE.geometry,
    );

    let pairs = match_by(&w.boxes, &g.boxes, |b| b.rect, box_unlike);
    let metrics = font_metrics(g);
    for (wi, gi) in &pairs.matched {
        let lift = baseline_anchor(&w.boxes[*wi], &w.ink, metrics);
        compare_box(
            findings,
            notes,
            runs,
            shown,
            &w.boxes[*wi],
            &g.boxes[*gi],
            lift,
        );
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

    let pairs = match_by(
        &w.shadows,
        &g.shadows,
        |s| s.cast,
        |a, b| (a.blur - b.blur).abs(),
    );
    for (wi, gi) in &pairs.matched {
        compare_shadow(findings, notes, runs, &w.shadows[*wi], &g.shadows[*gi]);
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

    // Glyph positions only mean something when both draw the same faces, so
    // a side that draws glyphs must say with which.
    for (side, paint) in [("web", w), ("gpui", g)] {
        let glyphs = paint.ink.iter().filter(|i| i.is_glyph()).count();
        if glyphs > 0 && paint.fonts.is_empty() {
            findings.push(format!(
                "fonts: {side} drew {glyphs} glyphs but recorded no font"
            ));
        }
    }
    if !w.fonts.is_empty() && !g.fonts.is_empty() && !w.fonts.keys().eq(g.fonts.keys()) {
        findings.push(format!(
            "fonts: web {:?}, gpui {:?}",
            w.fonts.keys().collect::<Vec<_>>(),
            g.fonts.keys().collect::<Vec<_>>()
        ));
    }

    compare_ink(
        findings,
        notes,
        runs,
        shown,
        &w.ink,
        &g.ink,
        font_metrics(g),
    );
}

/// GPUI's font metrics (ascent and descent per em) when it drew the case
/// with one font: then every glyph has them.
fn font_metrics(g: &CasePaint) -> Option<[f32; 2]> {
    match g.font_metrics.values().collect::<Vec<_>>().as_slice() {
        [only] => Some(**only),
        _ => None,
    }
}

/// `shot`, a screenshot starting at `from` (CSS pixels from the case's
/// corner), as one of `size` starting at `to`. What `shot` does not cover
/// takes its top-left pixel, the page's background in the margin.
fn reframe(shot: &RgbaImage, from: [f32; 2], to: [f32; 2], size: (u32, u32)) -> RgbaImage {
    #[expect(clippy::cast_possible_truncation, reason = "whole device pixels")]
    let [dx, dy] = [0, 1].map(|k| ((to[k] - from[k]) * SCALE).round() as i64);
    let fill = *shot.get_pixel(0, 0);
    RgbaImage::from_fn(size.0, size.1, |x, y| {
        let (sx, sy) = (i64::from(x) + dx, i64::from(y) + dy);
        u32::try_from(sx)
            .ok()
            .zip(u32::try_from(sy).ok())
            .filter(|&(sx, sy)| sx < shot.width() && sy < shot.height())
            .map_or(fill, |(sx, sy)| *shot.get_pixel(sx, sy))
    })
}

fn load(path: &Path) -> Result<RgbaImage, String> {
    image::open(path)
        .map(|i| i.to_rgba8())
        .map_err(|e| format!("{}: {e}", path.display()))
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

/// Where the web side's text elements are and how far GPUI's text rounding
/// can move what follows them. GPUI's text element rounds its width up to a
/// whole pixel (`elements/text.rs` in gpui-pre), so a text element `w` wide
/// in the browser is `ceil(w)` wide in GPUI, and what follows it on its row
/// moves right by the difference. Nothing in a port can change that; any
/// move beyond it is a real difference.
struct TextRuns {
    /// Each text element's ink bounds (over the rows of a painted box it is
    /// alone in), with its run id and how much wider GPUI lays it out.
    runs: Vec<(u32, [f32; 4], f32)>,
    /// Areas whose rightward move was accepted, with the move, in CSS pixels:
    /// the screenshot comparison lets pixels there move as far.
    moved: RefCell<Vec<([f32; 4], f32)>>,
    /// Areas whose move up or down onto Chrome's baseline was accepted
    /// (`baseline_anchor`), with the move, in CSS pixels.
    lifted: RefCell<Vec<([f32; 4], f32)>>,
}

/// How much wider GPUI lays out a text element the browser makes `width`
/// wide: `ceil(width) - width`. Chrome and GPUI shape the same text a few
/// hundredths of a pixel apart, so a width just under a whole pixel can
/// round up past it in GPUI.
fn rounding(width: Option<f32>) -> f32 {
    const SHAPING: f32 = 0.02;
    width.map_or(1.0, |w| (w + SHAPING).ceil() - w)
}

impl TextRuns {
    /// A text element alone in a painted box (a key, a badge) is that box in
    /// its row: the box moves what follows it on all the rows it spans, not
    /// only those its ink does. `boxes` are the web side's painted boxes.
    fn new(ink: &[Ink], widths: &[RunWidth], boxes: &[PaintBox]) -> Self {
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
        let width = |run: u32| widths.iter().find(|w| w.run == run).map(|w| w.width);
        const SLACK: f32 = 0.5;
        let holds = |b: [f32; 4], r: [f32; 4]| {
            r[0] >= b[0] - SLACK
                && r[1] >= b[1] - SLACK
                && r[0] + r[2] <= b[0] + b[2] + SLACK
                && r[1] + r[3] <= b[1] + b[3] + SLACK
        };
        let rows = |run: u32, rect: [f32; 4]| {
            let alone = |b: &[f32; 4]| {
                runs.iter().all(|(other, o)| {
                    *other == run || {
                        let (cx, cy) = (o[0] + o[2] / 2.0, o[1] + o[3] / 2.0);
                        !(cx >= b[0] && cx <= b[0] + b[2] && cy >= b[1] && cy <= b[1] + b[3])
                    }
                })
            };
            let chip = boxes
                .iter()
                .map(|b| b.rect)
                .filter(|b| holds(*b, rect) && alone(b))
                .min_by(|a, b| (a[2] * a[3]).total_cmp(&(b[2] * b[3])));
            match chip {
                Some(b) => {
                    let (top, bottom) = (rect[1].min(b[1]), (rect[1] + rect[3]).max(b[1] + b[3]));
                    [rect[0], top, rect[2], bottom - top]
                }
                None => rect,
            }
        };
        Self {
            runs: runs
                .iter()
                .map(|(&run, &rect)| (run, rows(run, rect), rounding(width(run))))
                .collect(),
            moved: RefCell::new(Vec::new()),
            lifted: RefCell::new(Vec::new()),
        }
    }

    fn overlaps_rows(run: [f32; 4], top: f32, bottom: f32) -> bool {
        run[1] < bottom && top < run[1] + run[3]
    }

    /// How far the text elements wholly left of `x` on the rows from `top`
    /// to `bottom`, other than `own`, can move what starts at `x`.
    fn before(&self, x: f32, top: f32, bottom: f32, own: Option<u32>) -> f32 {
        // Ink can overhang its element's advance a little.
        const OVERHANG: f32 = 1.0;
        self.runs
            .iter()
            .filter(|(id, r, _)| {
                Some(*id) != own
                    && r[0] + r[2] <= x + OVERHANG
                    && Self::overlaps_rows(*r, top, bottom)
            })
            .map(|(_, _, extra)| extra)
            .sum()
    }

    /// How much the text elements side by side within `rect` can widen it:
    /// the most on any one row.
    fn across(&self, rect: [f32; 4]) -> f32 {
        const EDGE: f32 = 1.0;
        let inside: Vec<([f32; 4], f32)> = self
            .runs
            .iter()
            .map(|(_, r, extra)| (*r, *extra))
            .filter(|(r, _)| r[0] >= rect[0] - EDGE && r[0] + r[2] <= rect[0] + rect[2] + EDGE)
            .filter(|(r, _)| Self::overlaps_rows(*r, rect[1], rect[1] + rect[3]))
            .collect();
        inside
            .iter()
            .map(|(r, _)| {
                inside
                    .iter()
                    .filter(|(o, _)| Self::overlaps_rows(*o, r[1], r[1] + r[3]))
                    .map(|(_, extra)| extra)
                    .sum::<f32>()
            })
            .fold(0.0, f32::max)
    }

    /// How far the text elements on the rows from `top` to `bottom` that
    /// reach past `x`, `own` among them, can move what starts at `x` left.
    /// Content anchored at a row's end (`margin-left: auto`, an end slot)
    /// grows to the left when GPUI widens it or what follows it.
    fn after(&self, x: f32, top: f32, bottom: f32) -> f32 {
        const OVERHANG: f32 = 1.0;
        self.runs
            .iter()
            .filter(|(_, r, _)| r[0] + r[2] > x + OVERHANG && Self::overlaps_rows(*r, top, bottom))
            .map(|(_, _, extra)| extra)
            .sum()
    }

    /// How far GPUI's text rounding can move a left edge at `x`: left and
    /// right.
    fn moves(&self, x: f32, top: f32, bottom: f32, own: Option<u32>) -> [f32; 2] {
        [self.after(x, top, bottom), self.before(x, top, bottom, own)]
    }

    /// Compares a left edge or width that GPUI's text rounding can push left
    /// or right (or widen) by up to `allowance` pixels (left, right) beyond
    /// `tolerance`. `area` is what moves when it does, for the screenshot
    /// comparison.
    #[allow(clippy::too_many_arguments)]
    fn check(
        &self,
        findings: &mut Vec<String>,
        notes: &mut Vec<String>,
        what: &str,
        web: f32,
        gpui: f32,
        tolerance: f32,
        [left, right]: [f32; 2],
        area: Option<[f32; 4]>,
    ) {
        let moved = gpui - web;
        let allowance = if moved < 0.0 { left } else { right };
        if allowance > 0.0
            && moved.abs() > tolerance + 1e-3
            && moved.abs() <= tolerance.max(0.0) + allowance + 1e-3
        {
            if let Some([x, y, width, height]) = area {
                // The screenshot comparison lets pixels move right from the
                // area; a leftward move starts that far further left.
                let start = x + moved.min(0.0);
                self.moved
                    .borrow_mut()
                    .push(([start, y, width, height], moved.abs()));
            }
            notes.push(format!(
                "{what}: web {web}, gpui {gpui} ({TEXT_WIDTH_NOTE}; up to {allowance:.2} on its row)"
            ));
        } else {
            num(findings, what, web, gpui, tolerance);
        }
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
    // An 8-bit alpha faded by half can unfade to a little over 1.
    let alpha = |c: [u8; 4]| (f32::from(c[3]) / 255.0 / opacity).min(1.0);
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
    shown: Shown<'_>,
    w: &PaintBox,
    g: &PaintBox,
    lift: Option<f32>,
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
        runs.moves(x, y, y + height, None),
        Some(w.rect),
    );
    let lift = lift.filter(|lift| {
        let (raw, lifted) = (g.rect[1] - w.rect[1], g.rect[1] + lift - w.rect[1]);
        raw.abs() > TOLERANCE.geometry + 1e-3 && lifted.abs() <= TOLERANCE.geometry + 1e-3
    });
    if let Some(lift) = lift {
        let top = w.rect[1].min(g.rect[1]);
        runs.lifted
            .borrow_mut()
            .push(([x, top, width, height], lift.abs()));
        notes.push(format!(
            "{what} y: web {}, gpui {} moved {lift:+.2}px onto Chrome's baseline with its line's glyphs: it sits on that baseline",
            w.rect[1], g.rect[1]
        ));
    } else {
        num(
            findings,
            &format!("{what} y"),
            w.rect[1],
            g.rect[1],
            TOLERANCE.geometry,
        );
    }
    runs.check(
        findings,
        notes,
        &format!("{what} width"),
        width,
        g.rect[2],
        TOLERANCE.geometry,
        [0.0, runs.across(w.rect)],
        Some(w.rect),
    );
    num(
        findings,
        &format!("{what} height"),
        w.rect[3],
        g.rect[3],
        TOLERANCE.geometry,
    );
    let mut found = Vec::new();
    color(
        &mut found,
        &format!("{what} background"),
        w.background.as_deref(),
        g.background.as_deref(),
    );
    // A box inside a faded group (a disabled switch's thumb) composites over
    // what the group paints under it before the group fades. GPUI has no
    // group opacity, so such a box paints opaque in the color Chrome shows.
    if !found.is_empty()
        && w.opacity.is_some()
        && paints_what_chrome_shows(g.background.as_deref(), shown.center(w.rect))
    {
        notes.push(format!(
            "{what} background: web {} in a group faded to {}, gpui {}, what Chrome shows there (GPUI has no group opacity, so a box over a faded fill paints the composited color)",
            w.background.as_deref().unwrap_or("none"),
            w.opacity.unwrap_or(1.0),
            g.background.as_deref().unwrap_or("none"),
        ));
        found.clear();
    }
    findings.extend(found);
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
    runs: &TextRuns,
    w: &PaintShadow,
    g: &PaintShadow,
) {
    let what = format!("shadow {}", w.what);
    // A shadow is cast from its box, so text rounding moves and widens it as
    // it does the box; its blur spreads that over the blur's reach.
    let [x, y, width, height] = w.cast;
    let reach = w.blur * 1.5;
    let area = [
        x - reach,
        y - reach,
        width + 2.0 * reach,
        height + 2.0 * reach,
    ];
    runs.check(
        findings,
        notes,
        &format!("{what} cast shape x"),
        x,
        g.cast[0],
        TOLERANCE.geometry,
        runs.moves(x, y, y + height, None),
        Some(area),
    );
    num(
        findings,
        &format!("{what} cast shape y"),
        y,
        g.cast[1],
        TOLERANCE.geometry,
    );
    runs.check(
        findings,
        notes,
        &format!("{what} cast shape width"),
        width,
        g.cast[2],
        TOLERANCE.geometry,
        [0.0, runs.across(w.cast)],
        Some(area),
    );
    num(
        findings,
        &format!("{what} cast shape height"),
        height,
        g.cast[3],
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
/// and images the same way. A glyph belongs to a line when at least half of
/// the shorter of the two overlaps: text centered beside two lines (a key
/// hint next to a label and a description) overlaps each by a pixel or so,
/// which Chrome's whole-pixel ink edges and GPUI's fractional ones would put
/// on either side of a fixed threshold. Lines come from glyphs alone: an
/// icon beside a line would stretch it, and a glyph near the stretched edge
/// (an underscore) could then fall on either side of it on the two sides.
fn reading_order(ink: &[Ink]) -> Vec<&Ink> {
    let (glyphs, shapes): (Vec<&Ink>, Vec<&Ink>) = ink.iter().partition(|i| i.is_glyph());
    let mut order = lines(glyphs);
    order.extend(lines(shapes));
    order
}

fn lines(ink: Vec<&Ink>) -> Vec<&Ink> {
    let mut by_top = ink;
    by_top.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
    let mut lines: Vec<([f32; 2], Vec<&Ink>)> = Vec::new();
    for glyph in by_top {
        let (top, bottom) = (glyph.rect[1], glyph.rect[1] + glyph.rect[3]);
        let joins = |[line_top, line_bottom]: [f32; 2]| {
            let overlap = bottom.min(line_bottom) - top.max(line_top);
            overlap > 0.0 && overlap >= 0.5 * (bottom - top).min(line_bottom - line_top)
        };
        match lines.last_mut() {
            Some((extent, glyphs)) if joins(*extent) => {
                extent[1] = extent[1].max(bottom);
                glyphs.push(glyph);
            }
            _ => lines.push(([top, bottom], vec![glyph])),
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

/// How far GPUI's `b` moves onto Chrome's baseline when it sits on a line of
/// text: `baseline_shift` of the glyph beside it, nearest along the line,
/// whose baseline the web box's bottom sits on. A box without text aligned
/// to a baseline (`align-self: baseline`, a list marker's dot) sits on its
/// line's baseline in each renderer, so it moves as that line's glyphs do.
/// Astryx's native port places such a marker from the platform's own font
/// metrics too (`Item.swift`, `firstLineCenterAboveBaseline`).
fn baseline_anchor(b: &PaintBox, ink: &[Ink], metrics: Option<[f32; 2]>) -> Option<f32> {
    let [x, y, width, height] = b.rect;
    let gap = |r: [f32; 4]| (r[0] - (x + width)).max(x - (r[0] + r[2]));
    ink.iter()
        .filter(|i| {
            i.text
                .and_then(|t| t.baseline)
                .is_some_and(|base| (base - (y + height)).abs() <= TOLERANCE.geometry)
                && gap(i.rect) > 0.0
        })
        .min_by(|a, c| gap(a.rect).total_cmp(&gap(c.rect)))
        .and_then(|i| baseline_shift(i, metrics))
        .filter(|shift| shift.abs() >= 0.01)
}

fn compare_ink(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    runs: &TextRuns,
    shown: Shown<'_>,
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
        let moves = runs.moves(x, y, y + height, a.text.map(|t| t.run));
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
                    moves,
                    Some(a.rect),
                );
            } else {
                num(findings, &what, ea[k], eb[k], TOLERANCE.glyph);
            }
        }
        let mut found = Vec::new();
        color(
            &mut found,
            &format!("{what} color"),
            Some(&a.color),
            Some(&b.color),
        );
        // A translucent mark in a faded group (a disabled checkbox's check),
        // which GPUI paints opaque: see `compare_box`.
        let faded = parse_hex(&a.color).is_some_and(|c| c[3] < 255);
        if !found.is_empty()
            && faded
            && paints_what_chrome_shows(Some(&b.color), shown.strongest(a.rect))
        {
            notes.push(format!(
                "{what} color: web {} faded, gpui {}, what Chrome shows there (GPUI has no group opacity, so a mark over a faded fill paints the composited color)",
                a.color, b.color
            ));
            found.clear();
        }
        findings.extend(found);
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

/// Pairs items by the closest rectangles, greedily. Items on the same
/// rectangle (a press layer over its box) pair by `unlike`, how different
/// they look, as the two sides may list them in different orders.
fn match_by<T>(
    web: &[T],
    gpui: &[T],
    rect: impl Fn(&T) -> [f32; 4],
    unlike: impl Fn(&T, &T) -> f32,
) -> Pairs {
    let mut costs = Vec::new();
    for (i, a) in web.iter().enumerate() {
        for (j, b) in gpui.iter().enumerate() {
            let (ra, rb) = (rect(a), rect(b));
            let cost: f32 = ra.iter().zip(rb).map(|(x, y)| (x - y).abs()).sum();
            costs.push((cost, unlike(a, b), i, j));
        }
    }
    costs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let (mut used_w, mut used_g) = (vec![false; web.len()], vec![false; gpui.len()]);
    let mut matched = Vec::new();
    for (_, _, i, j) in costs {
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

/// How different two boxes on the same rectangle look: their border widths
/// and corner radii apart.
fn box_unlike(a: &PaintBox, b: &PaintBox) -> f32 {
    let apart = |x: &[f32], y: &[f32]| -> f32 { x.iter().zip(y).map(|(p, q)| (p - q).abs()).sum() };
    apart(&a.border, &b.border) + apart(&a.radii, &b.radii)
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

/// A text element's glyphs: where each side draws them, grown by a CSS pixel
/// for their antialiasing (its mask), in CSS pixels.
struct TextMask {
    run: u32,
    /// The characters, to name it in findings.
    text: String,
    /// The web glyphs' bounds.
    bounds: [f32; 4],
    /// Each web glyph and the GPUI ink paired with it.
    areas: Vec<[f32; 4]>,
    /// `baseline_shift` of its first glyph.
    shift: f32,
    /// Partly under another element (a scroll arrow over a tab strip's
    /// edge): its pixels show that element, beside glyphs that bleed into
    /// their neighbors' areas, so `text_ink` cannot read its ink. Its
    /// recorded ink still counts.
    covered: bool,
}

/// Each text element's mask. Two text rasterizers never agree pixel for
/// pixel, so the screenshot comparison skips the masks; glyphs are compared
/// by their recorded ink and color, and each mask by the ink its pixels show
/// (`text_ink`).
fn text_masks(w: &CasePaint, g: &CasePaint, metrics: Option<[f32; 2]>) -> Vec<TextMask> {
    let (web, gpui) = (reading_order(&w.ink), reading_order(&g.ink));
    let paired = web.len() == gpui.len();
    let grow = |[x, y, width, height]: [f32; 4]| [x - 1.0, y - 1.0, width + 2.0, height + 2.0];
    let mut masks: Vec<TextMask> = Vec::new();
    let covered: Vec<u32> = web
        .iter()
        .filter(|i| i.covered)
        .filter_map(|i| i.text.map(|t| t.run))
        .collect();
    for (k, ink) in web.iter().enumerate() {
        let Some(line) = ink.text else { continue };
        let index = match masks.iter().position(|m| m.run == line.run) {
            Some(index) => index,
            None => {
                masks.push(TextMask {
                    run: line.run,
                    text: String::new(),
                    bounds: ink.rect,
                    areas: Vec::new(),
                    shift: baseline_shift(ink, metrics).unwrap_or(0.0),
                    covered: covered.contains(&line.run),
                });
                masks.len() - 1
            }
        };
        let mask = &mut masks[index];
        let ch = ink
            .what
            .strip_prefix("glyph '")
            .and_then(|s| s.strip_suffix('\''));
        mask.text.push_str(ch.unwrap_or("?"));
        mask.bounds = union(mask.bounds, ink.rect);
        mask.areas.push(grow(ink.rect));
        if paired {
            mask.areas.push(grow(gpui[k].rect));
        }
    }
    masks
}

fn union(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (left, top) = (a[0].min(b[0]), a[1].min(b[1]));
    let (right, bottom) = (
        (a[0] + a[2]).max(b[0] + b[2]),
        (a[1] + a[3]).max(b[1] + b[3]),
    );
    [left, top, right - left, bottom - top]
}

/// The ink a screenshot shows inside `areas` (left, top, right, bottom in
/// screenshot pixels), measured from their most common color, the
/// background the text is drawn on.
struct ShotInk {
    /// The bounds of the pixels at least half as far from the background as
    /// the strongest, so they do not depend on the text's contrast; the same
    /// edges. `None` when nothing is further than half of
    /// `TOLERANCE.pixel`, which is noise.
    bounds: Option<[u32; 4]>,
    /// The largest channel difference from the background: the text's
    /// contrast.
    strongest: u8,
}

fn ink_bounds(img: &RgbaImage, areas: &[[f32; 4]]) -> ShotInk {
    let inside = |x: u32, y: u32| {
        #[expect(clippy::cast_precision_loss, reason = "screenshot sizes")]
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        areas
            .iter()
            .any(|[l, t, r, b]| cx >= *l && cx < *r && cy >= *t && cy < *b)
    };
    let pixels = || {
        (0..img.height())
            .flat_map(|y| (0..img.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| inside(x, y))
    };
    let mut counts = BTreeMap::<[u8; 4], u32>::new();
    for (x, y) in pixels() {
        *counts.entry(img.get_pixel(x, y).0).or_default() += 1;
    }
    let mut ink = ShotInk {
        bounds: None,
        strongest: 0,
    };
    let Some((background, _)) = counts.into_iter().max_by_key(|&(_, n)| n) else {
        return ink;
    };
    let delta = |x, y| {
        let p: [u8; 4] = img.get_pixel(x, y).0;
        p.iter()
            .zip(background)
            .map(|(p, q)| p.abs_diff(q))
            .max()
            .unwrap_or(0)
    };
    ink.strongest = pixels().map(|(x, y)| delta(x, y)).max().unwrap_or(0);
    if ink.strongest <= TOLERANCE.pixel / 2 {
        return ink;
    }
    let half = ink.strongest.div_ceil(2);
    let bounds = &mut ink.bounds;
    for (x, y) in pixels() {
        if delta(x, y) >= half {
            let [l, t, r, b] = bounds.get_or_insert([x, y, x + 1, y + 1]);
            (*l, *t, *r, *b) = ((*l).min(x), (*t).min(y), (*r).max(x + 1), (*b).max(y + 1));
        }
    }
    ink
}

/// Compares the ink each text element's pixels show, so a glyph that is
/// recorded but drawn wrong (twice, clipped, faded, under something) still
/// fails: its bounds, with GPUI's moved onto Chrome's baseline as
/// `compare_ink` does, within the glyph tolerance and a device pixel, and
/// its contrast, within `TOLERANCE.pixel` like any screenshot pixel. Text
/// so faint that only one side clears the noise floor is judged by contrast
/// alone. A text element inside the case's `fuzzy` rect may differ in
/// contrast by up to its `maxDelta`.
#[allow(clippy::too_many_arguments)]
fn text_ink(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    runs: &TextRuns,
    masks: &[TextMask],
    web: &RgbaImage,
    gpui: &RgbaImage,
    origin: [f32; 2],
    fuzzy: Option<&Fuzzy>,
) {
    let to_shot = |r: [f32; 4]| {
        [
            r[0] - origin[0],
            r[1] - origin[1],
            r[0] + r[2] - origin[0],
            r[1] + r[3] - origin[1],
        ]
        .map(|v| v * SCALE)
    };
    #[expect(clippy::cast_precision_loss, reason = "screenshot sizes")]
    let to_css = |b: [u32; 4]| {
        let css = |v: u32, at: f32| v as f32 / SCALE + at;
        [
            css(b[0], origin[0]),
            css(b[1], origin[1]),
            css(b[2], origin[0]),
            css(b[3], origin[1]),
        ]
    };
    // Chrome places glyphs at fractional positions, GPUI on whole device
    // pixels; bounds read from pixels round each to a device pixel.
    let tolerance = TOLERANCE.glyph + 1.0 / SCALE;
    for mask in masks.iter().filter(|m| !m.covered) {
        let areas: Vec<[f32; 4]> = mask.areas.iter().map(|&r| to_shot(r)).collect();
        let what = format!("text {:?} screenshot ink", mask.text);
        let (a, b) = (ink_bounds(web, &areas), ink_bounds(gpui, &areas));
        let (ea, eb) = match (a.bounds, b.bounds) {
            (None, None) => continue,
            (Some(a), Some(b)) => (to_css(a), to_css(b)),
            // Text faint enough that one side falls under the noise floor
            // while the other barely clears it has no edges to compare; its
            // contrast still has to match like any screenshot pixel.
            _ if a.strongest.abs_diff(b.strongest) <= TOLERANCE.pixel => {
                notes.push(format!(
                    "{what}: faint on both sides (strongest {} and {} from the background), contrast within tolerance",
                    a.strongest, b.strongest
                ));
                continue;
            }
            _ => {
                let side = |s: &ShotInk| {
                    let ink = if s.bounds.is_some() { "ink" } else { "none" };
                    format!("{ink} (strongest {} from the background)", s.strongest)
                };
                findings.push(format!("{what}: web {}, gpui {}", side(&a), side(&b)));
                continue;
            }
        };
        let contrast = a.strongest.abs_diff(b.strongest);
        if contrast > TOLERANCE.pixel {
            let covered = fuzzy.filter(|f| {
                let ([fx, fy, fw, fh], [x, y, w, h]) = (f.rect, mask.bounds);
                x >= fx && y >= fy && x + w <= fx + fw && y + h <= fy + fh
            });
            let message = format!(
                "{what} contrast: web {}, gpui {} from the background",
                a.strongest, b.strongest
            );
            match covered {
                Some(f) if contrast <= f.max_delta => {
                    notes.push(format!(
                        "{message}, within the case's declared maxDelta {}: {}",
                        f.max_delta, f.reason
                    ));
                }
                _ => findings.push(message),
            }
        }
        let [x, y, _, height] = mask.bounds;
        let moves = runs.moves(x, y, y + height, Some(mask.run));
        for (k, edge) in ["left", "top", "right", "bottom"].iter().enumerate() {
            let what = format!("{what} {edge}");
            if k % 2 == 0 {
                runs.check(
                    findings,
                    notes,
                    &what,
                    ea[k],
                    eb[k],
                    tolerance,
                    moves,
                    Some(mask.bounds),
                );
            } else {
                num(findings, &what, ea[k], eb[k] + mask.shift, tolerance);
            }
        }
    }
}

/// How two screenshots differ once rasterizer noise is set aside.
pub(crate) struct PixelDiff {
    /// Screenshot pixels with no close match within `SHIFT` pixels in the
    /// other screenshot, in either direction.
    pub pixels: u32,
    /// The largest channel difference among those pixels.
    pub max_delta: u8,
    /// The screenshot pixels they span: left, top, right, bottom (exclusive).
    pub bounds: Option<[u32; 4]>,
    /// Those inside the case's fuzzy rect, and the rest.
    pub inside: Tally,
    pub outside: Tally,
}

/// Some differing pixels: how many, and the largest channel difference.
#[derive(Clone, Copy, Default)]
pub(crate) struct Tally {
    pub pixels: u32,
    pub max_delta: u8,
}

impl Tally {
    fn add(&mut self, delta: u8) {
        self.pixels += 1;
        self.max_delta = self.max_delta.max(delta);
    }
}

/// How far, in screenshot pixels, a pixel may move and still match outside
/// what text rounding moved: half a CSS pixel at the screenshots' 2x. Two rasterizers place antialiased edges
/// and glyph stems a fraction of a pixel apart; anything missing, extra,
/// recolored or moved further still differs.
const SHIFT: i64 = 1;

/// Writes web | GPUI | difference side by side; the difference shows the
/// pixels `PixelDiff` counts in red, the skipped `glyphs` (left, top,
/// right, bottom in screenshot pixels) in gray and the `fuzzy` rect (the
/// same edges) in blue. Within each `moved` area, a pixel may move across
/// and up or down by the area's shifts.
fn pixel_diff(
    a: &RgbaImage,
    b: &RgbaImage,
    out: &Path,
    glyphs: &[[f32; 4]],
    moved: &[([f32; 4], [i64; 2])],
    fuzzy: Option<[f32; 4]>,
) -> Result<PixelDiff, String> {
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
    let nearest = |p: Rgba<u8>, other: &RgbaImage, x: i64, y: i64, [shift_x, shift_y]: [i64; 2]| {
        let mut best = u8::MAX;
        for dy in -shift_y..=shift_y {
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
        bounds: None,
        inside: Tally::default(),
        outside: Tally::default(),
    };
    for y in 0..i64::from(h) {
        for x in 0..i64::from(w) {
            let (pa, pb) = (px(a, x, y), px(b, x, y));
            #[expect(clippy::cast_precision_loss, reason = "screenshot sizes")]
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let inside = |[l, t, r, b]: &[f32; 4]| cx >= *l && cx < *r && cy >= *t && cy < *b;
            let skipped = glyphs.iter().any(inside);
            let allowed = fuzzy.as_ref().is_some_and(inside);
            let shift = moved
                .iter()
                .filter(|(area, _)| inside(area))
                .fold([SHIFT; 2], |[sx, sy], (_, [x, y])| [sx.max(*x), sy.max(*y)]);
            let worst = if skipped {
                0
            } else {
                nearest(pa, b, x, y, shift).max(nearest(pb, a, x, y, shift))
            };
            let differs = worst > TOLERANCE.pixel;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "within the sheet"
            )]
            let (sx, sy) = (x as u32, y as u32);
            if differs {
                diff.pixels += 1;
                diff.max_delta = diff.max_delta.max(worst);
                if allowed {
                    diff.inside.add(worst);
                } else {
                    diff.outside.add(worst);
                }
                let [l, t, r, b] = diff.bounds.get_or_insert([sx, sy, sx + 1, sy + 1]);
                (*l, *t, *r, *b) = (
                    (*l).min(sx),
                    (*t).min(sy),
                    (*r).max(sx + 1),
                    (*b).max(sy + 1),
                );
            }
            sheet.put_pixel(sx, sy, pa);
            sheet.put_pixel(w + sx, sy, pb);
            let shown = match (differs, skipped, allowed) {
                (true, ..) => Rgba([255, 255 - worst, 255 - worst, 255]),
                (false, true, _) => Rgba([228, 228, 228, 255]),
                (false, false, true) => Rgba([224, 236, 255, 255]),
                (false, false, false) => Rgba([255, 255, 255, 255]),
            };
            sheet.put_pixel(2 * w + sx, sy, shown);
        }
    }
    sheet
        .save(out)
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(diff)
}

/// Findings and notes for a case's screenshot difference. Undeclared, it
/// may have `TOLERANCE.differing_pixels`. A `fuzzy` case may also have
/// its declared pixels, each within its `maxDelta`, inside its `rect`; outside
/// the rect the undeclared budget holds.
fn judge_pixels(
    diff: &PixelDiff,
    fuzzy: Option<&Fuzzy>,
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
) {
    let budget = TOLERANCE.differing_pixels;
    let (inside, outside) = (diff.inside, diff.outside);
    let Some(f) = fuzzy else {
        if outside.pixels > budget {
            findings.push(format!(
                "pixels: {} screenshot pixels differ by up to {} (allowed {budget}); see the diff image",
                outside.pixels, outside.max_delta
            ));
        }
        return;
    };
    let rect = format!("{:?}", f.rect);
    if outside.pixels > budget {
        findings.push(format!(
            "pixels: {} screenshot pixels outside the fuzzy rect {rect} differ by up to {} (allowed {budget}); see the diff image",
            outside.pixels, outside.max_delta
        ));
    }
    if inside.pixels > f.pixels {
        findings.push(format!(
            "pixels: {} screenshot pixels in the fuzzy rect {rect} differ (allowed {}); see the diff image",
            inside.pixels, f.pixels
        ));
    }
    if inside.max_delta > f.max_delta {
        findings.push(format!(
            "pixels: a screenshot pixel in the fuzzy rect {rect} differs by {} (allowed maxDelta {}); see the diff image",
            inside.max_delta, f.max_delta
        ));
    }
    if inside.pixels <= f.pixels && inside.max_delta <= f.max_delta {
        notes.push(format!(
            "{} screenshot pixels in {rect} differ by up to {}, within the case's declared {} by up to {}: {}",
            inside.pixels, inside.max_delta, f.pixels, f.max_delta, f.reason
        ));
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::TextLine;

    fn diff(inside: (u32, u8), outside: (u32, u8)) -> PixelDiff {
        let tally = |(pixels, max_delta)| Tally { pixels, max_delta };
        let (inside, outside) = (tally(inside), tally(outside));
        PixelDiff {
            pixels: inside.pixels + outside.pixels,
            max_delta: inside.max_delta.max(outside.max_delta),
            bounds: None,
            inside,
            outside,
        }
    }

    fn judge(diff: &PixelDiff, fuzzy: Option<&Fuzzy>) -> (Vec<String>, Vec<String>) {
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        judge_pixels(diff, fuzzy, &mut findings, &mut notes);
        (findings, notes)
    }

    const FUZZY: Fuzzy = Fuzzy {
        pixels: 150,
        max_delta: 80,
        rect: [0.0, 0.0, 24.0, 24.0],
        reason: String::new(),
    };

    #[test]
    fn undeclared_cases_have_the_default_budget() {
        let budget = TOLERANCE.differing_pixels;
        assert!(judge(&diff((0, 0), (budget, 255)), None).0.is_empty());
        let (findings, _) = judge(&diff((0, 0), (budget + 1, 40)), None);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("allowed 100"), "{findings:?}");
    }

    #[test]
    fn fuzzy_allows_its_pixels_in_its_rect_only() {
        let (findings, notes) = judge(&diff((150, 80), (100, 200)), Some(&FUZZY));
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(notes.len(), 1);

        let outside = judge(&diff((0, 0), (101, 40)), Some(&FUZZY)).0;
        assert!(outside[0].contains("outside the fuzzy rect"), "{outside:?}");

        let many = judge(&diff((151, 40), (0, 0)), Some(&FUZZY)).0;
        assert!(many[0].contains("allowed 150"), "{many:?}");

        let strong = judge(&diff((10, 81), (0, 0)), Some(&FUZZY)).0;
        assert!(strong[0].contains("allowed maxDelta 80"), "{strong:?}");
    }

    /// A 20 by 12 CSS pixel screenshot, white, with a gray block in device
    /// pixels (left, top, right, bottom) standing in for a glyph.
    fn shot(glyph: Option<([u32; 4], u8)>) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(40, 24, Rgba([255; 4]));
        if let Some(([l, t, r, b], gray)) = glyph {
            for y in t..b {
                for x in l..r {
                    img.put_pixel(x, y, Rgba([gray, gray, gray, 255]));
                }
            }
        }
        img
    }

    const GLYPH: [u32; 4] = [10, 6, 18, 14];

    fn down(by: u32) -> [u32; 4] {
        let [l, t, r, b] = GLYPH;
        [l, t + by, r, b + by]
    }

    fn text_check(
        web: &RgbaImage,
        gpui: &RgbaImage,
        fuzzy: Option<&Fuzzy>,
    ) -> (Vec<String>, Vec<String>) {
        text_check_from([0.0, 0.0], web, gpui, fuzzy)
    }

    /// `text_check` with screenshots that start at `origin` from the case's
    /// corner, so the glyph lies that much further right and down in the case.
    fn text_check_from(
        origin: [f32; 2],
        web: &RgbaImage,
        gpui: &RgbaImage,
        fuzzy: Option<&Fuzzy>,
    ) -> (Vec<String>, Vec<String>) {
        let [ox, oy] = origin;
        let mask = TextMask {
            run: 0,
            text: "x".into(),
            bounds: [5.0 + ox, 3.0 + oy, 4.0, 4.0],
            areas: vec![[3.0 + ox, 1.0 + oy, 8.0, 10.0]],
            shift: 0.0,
            covered: false,
        };
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        let runs = TextRuns::new(&[], &[], &[]);
        text_ink(
            &mut findings,
            &mut notes,
            &runs,
            &[mask],
            web,
            gpui,
            origin,
            fuzzy,
        );
        (findings, notes)
    }

    #[test]
    fn text_ink_matches_the_same_glyph_and_a_device_pixel_off() {
        let web = shot(Some((GLYPH, 0)));
        assert!(text_check(&web, &web, None).0.is_empty());
        let (findings, _) = text_check(&web, &shot(Some((down(2), 0))), None);
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn text_ink_finds_moved_missing_and_faded_glyphs() {
        let web = shot(Some((GLYPH, 0)));

        let moved = text_check(&web, &shot(Some((down(4), 0))), None).0;
        assert!(moved.iter().any(|f| f.contains("ink top")), "{moved:?}");
        assert!(moved.iter().any(|f| f.contains("ink bottom")), "{moved:?}");

        let missing = text_check(&web, &shot(None), None).0;
        assert!(
            missing[0].contains("web ink") && missing[0].contains("gpui none"),
            "{missing:?}"
        );

        let faint = text_check(&shot(Some((GLYPH, 255 - 16))), &shot(None), None);
        assert!(faint.0.is_empty(), "{faint:?}");
        let faint = text_check(
            &shot(Some((GLYPH, 255 - 22))),
            &shot(Some((GLYPH, 255 - 16))),
            None,
        );
        assert!(
            faint.0.is_empty() && faint.1[0].contains("faint"),
            "{faint:?}"
        );
        let gone = text_check(&shot(Some((GLYPH, 255 - 40))), &shot(None), None).0;
        assert!(gone[0].contains("gpui none"), "{gone:?}");

        let faded = shot(Some((GLYPH, 128)));
        let found = text_check(&web, &faded, None).0;
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("contrast: web 255, gpui 127"),
            "{found:?}"
        );

        let mut fuzzy = Fuzzy {
            pixels: 0,
            max_delta: 128,
            rect: [4.0, 2.0, 6.0, 6.0],
            reason: "faded".into(),
        };
        let (findings, notes) = text_check(&web, &faded, Some(&fuzzy));
        assert!(findings.is_empty(), "{findings:?}");
        assert!(
            notes[0].contains("declared maxDelta 128: faded"),
            "{notes:?}"
        );
        fuzzy.max_delta = 127;
        assert_eq!(text_check(&web, &faded, Some(&fuzzy)).0.len(), 1);
        fuzzy.max_delta = 128;
        fuzzy.rect = [6.0, 2.0, 6.0, 6.0];
        assert_eq!(
            text_check(&web, &faded, Some(&fuzzy)).0.len(),
            1,
            "the rect must hold the text"
        );
    }

    #[test]
    fn text_ink_reads_screenshots_from_their_origin() {
        let web = shot(Some((GLYPH, 0)));
        // An overlay case's screenshot can start above and left of the case
        // by more than the margin, or below and right of it.
        for origin in [[0.0, 0.0], [-12.0, -12.0], [-30.5, -64.0], [4.0, 0.0]] {
            let same = text_check_from(origin, &web, &web, None).0;
            assert!(same.is_empty(), "{origin:?}: {same:?}");
            let moved = text_check_from(origin, &web, &shot(Some((down(4), 0))), None).0;
            let top = format!("ink top: web {}, gpui {}", 3.0 + origin[1], 5.0 + origin[1]);
            assert!(
                moved.iter().any(|f| f.contains(&top)),
                "{origin:?}: {moved:?}"
            );
        }
    }

    #[test]
    fn glyphs_without_fonts_fail() {
        let line = TextLine {
            size: 12.0,
            line_height: None,
            ascent: 11.0,
            descent: 3.0,
            baseline: None,
            run: 0,
        };
        let ink = |text, glyph| Ink {
            rect: [0.0, 0.0, 4.0, 4.0],
            color: "#000000FF".into(),
            what: "glyph 'x'".into(),
            text,
            glyph,
            covered: false,
        };
        let w = CasePaint {
            ink: vec![ink(Some(line), false)],
            fonts: BTreeMap::from([("Liberation Sans".into(), 1)]),
            ..CasePaint::default()
        };
        let g = CasePaint {
            ink: vec![ink(None, true)],
            ..CasePaint::default()
        };
        let runs = TextRuns::new(&w.ink, &w.runs, &w.boxes);
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        compare_case(
            &w,
            &g,
            &runs,
            [0.0, 0.0],
            Shown::NONE,
            &mut findings,
            &mut notes,
        );
        assert_eq!(findings, ["fonts: gpui drew 1 glyphs but recorded no font"]);
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn line(run: u32) -> TextLine {
        TextLine {
            size: 14.0,
            line_height: Some(20.0004),
            ascent: 13.0,
            descent: 3.0,
            baseline: None,
            run,
        }
    }

    fn web_glyph(rect: [f32; 4], run: u32) -> Ink {
        Ink {
            rect,
            color: "#000000FF".into(),
            what: "glyph 'x'".into(),
            text: Some(line(run)),
            glyph: false,
            covered: false,
        }
    }

    fn gpui_glyph(rect: [f32; 4]) -> Ink {
        Ink {
            rect,
            color: "#000000FF".into(),
            what: "sprite".into(),
            text: None,
            glyph: true,
            covered: false,
        }
    }

    fn no_runs() -> TextRuns {
        TextRuns::new(&[], &[], &[])
    }

    #[test]
    fn match_by_pairs_closest_rects_then_least_unlike() {
        let rect = |t: &([f32; 4], f32)| t.0;
        let unlike = |a: &([f32; 4], f32), b: &([f32; 4], f32)| (a.1 - b.1).abs();
        let web = [
            ([0.0, 0.0, 10.0, 10.0], 0.0),
            ([20.0, 0.0, 10.0, 10.0], 0.0),
        ];
        let gpui = [
            ([21.0, 0.0, 10.0, 10.0], 0.0),
            ([0.0, 0.0, 10.0, 10.0], 0.0),
            ([100.0, 0.0, 10.0, 10.0], 0.0),
        ];
        let pairs = match_by(&web, &gpui, rect, unlike);
        assert_eq!(pairs.matched, [(0, 1), (1, 0)]);
        assert!(pairs.web_only.is_empty());
        assert_eq!(pairs.gpui_only, [2]);

        // Same rectangle: a press layer over its box, listed in either order.
        let same = [0.0, 0.0, 10.0, 10.0];
        let pairs = match_by(
            &[(same, 1.0), (same, 2.0)],
            &[(same, 2.0), (same, 1.0)],
            rect,
            unlike,
        );
        assert_eq!(pairs.matched, [(0, 1), (1, 0)]);
    }

    #[test]
    fn text_rounding_allowance_is_what_ceil_adds() {
        assert!(close(rounding(None), 1.0));
        assert!(close(rounding(Some(9.5)), 0.5));
        // Just under a whole pixel, GPUI's shaping can round past it.
        assert!(close(rounding(Some(9.99)), 1.01));

        let ink = [
            web_glyph([0.0, 0.0, 10.0, 10.0], 0),
            web_glyph([12.0, 0.0, 10.0, 10.0], 1),
        ];
        let widths = [
            RunWidth { run: 0, width: 9.5 },
            RunWidth {
                run: 1,
                width: 10.25,
            },
        ];
        let runs = TextRuns::new(&ink, &widths, &[]);
        assert!(close(runs.before(12.0, 0.0, 10.0, None), 0.5));
        assert!(
            close(runs.before(12.0, 0.0, 10.0, Some(0)), 0.0),
            "not its own"
        );
        assert!(
            close(runs.before(12.0, 20.0, 30.0, None), 0.0),
            "another row"
        );
        assert!(close(runs.across([0.0, 0.0, 30.0, 10.0]), 1.25));

        // Alone in a key's box, the first run moves what follows the box
        // on rows below its ink; a box holding both runs is no key.
        let key = PaintBox {
            rect: [-1.0, -2.0, 12.0, 24.0],
            ..paint_box()
        };
        let boxed = TextRuns::new(&ink, &widths, &[key]);
        assert!(close(boxed.before(12.0, 15.0, 20.0, None), 0.5));
        assert!(close(runs.before(12.0, 15.0, 20.0, None), 0.0));
        let both = PaintBox {
            rect: [-1.0, -2.0, 30.0, 24.0],
            ..paint_box()
        };
        let shared = TextRuns::new(&ink, &widths, &[both]);
        assert!(close(shared.before(12.0, 15.0, 20.0, None), 0.0));
        // What reaches past an edge can push it left: both runs from the
        // first's left edge, the second (its own) from inside it.
        assert!(close(runs.after(0.0, 0.0, 10.0), 1.25));
        assert!(close(runs.after(14.0, 0.0, 10.0), 0.75));
        assert!(close(runs.after(22.0, 0.0, 10.0), 0.0), "nothing after");
        assert!(close(runs.after(0.0, 20.0, 30.0), 0.0), "another row");

        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            12.9,
            0.5,
            [0.0, 0.5],
            Some([12.0, 0.0, 10.0, 10.0]),
        );
        assert!(findings.is_empty() && notes.len() == 1, "{findings:?}");
        assert_eq!(runs.moved.borrow().len(), 1);
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            13.1,
            0.5,
            [0.0, 0.5],
            None,
        );
        assert_eq!(findings.len(), 1, "beyond the allowance");
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            11.4,
            0.5,
            [0.0, 0.5],
            None,
        );
        assert_eq!(findings.len(), 2, "no leftward allowance");

        // Content anchored at the row's end moves left; the screenshot
        // comparison lets its pixels move from that far left.
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            11.1,
            0.5,
            [0.5, 0.0],
            Some([12.0, 0.0, 10.0, 10.0]),
        );
        assert_eq!(findings.len(), 2, "{findings:?}");
        let (area, by) = runs.moved.borrow()[1];
        assert!(close(area[0], 11.1) && close(by, 0.9), "{area:?} {by}");
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            10.9,
            0.5,
            [0.5, 0.0],
            None,
        );
        assert_eq!(findings.len(), 3, "beyond the leftward allowance");
    }

    #[test]
    fn a_box_on_a_baseline_moves_with_its_glyphs() {
        // GPUI's baseline 2px below Chrome's: chrome 15, gpui 17.
        let metrics = Some([1.0, 0.0]);
        let mut glyph = web_glyph([10.0, 4.0, 6.0, 10.0], 0);
        glyph.text = Some(TextLine {
            baseline: Some(16.0),
            ..line(0)
        });
        let dot = PaintBox {
            rect: [0.0, 10.0, 6.0, 6.0],
            ..paint_box()
        };
        let lift = baseline_anchor(&dot, std::slice::from_ref(&glyph), metrics);
        assert!(close(lift.unwrap(), -2.0), "{lift:?}");
        let gpui = PaintBox {
            rect: [0.0, 12.0, 6.0, 6.0],
            ..paint_box()
        };
        let runs = no_runs();
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        compare_box(
            &mut findings,
            &mut notes,
            &runs,
            Shown::NONE,
            &dot,
            &gpui,
            lift,
        );
        assert!(findings.is_empty(), "{findings:?}");
        assert!(notes[0].contains("onto Chrome's baseline"), "{notes:?}");
        assert_eq!(runs.lifted.borrow().len(), 1);

        // Moved further than the glyphs: a difference.
        let further = PaintBox {
            rect: [0.0, 13.0, 6.0, 6.0],
            ..paint_box()
        };
        let mut findings = Vec::new();
        compare_box(
            &mut findings,
            &mut Vec::new(),
            &no_runs(),
            Shown::NONE,
            &dot,
            &further,
            lift,
        );
        assert!(findings[0].starts_with("box <div> y"), "{findings:?}");

        // Not on the baseline, or around the glyph rather than beside it.
        let above = PaintBox {
            rect: [0.0, 8.0, 6.0, 6.0],
            ..paint_box()
        };
        assert!(baseline_anchor(&above, std::slice::from_ref(&glyph), metrics).is_none());
        let around = PaintBox {
            rect: [8.0, 0.0, 20.0, 16.0],
            ..paint_box()
        };
        assert!(baseline_anchor(&around, std::slice::from_ref(&glyph), metrics).is_none());
    }

    #[test]
    fn baseline_shift_uses_chromes_rounded_metrics() {
        // Liberation Sans at 14px on a 20px line: Chrome's baseline at 15,
        // GPUI's at 14.851.
        let shift = baseline_shift(&web_glyph([0.0; 4], 0), Some([0.905, 0.212]));
        assert!(close(shift.unwrap(), 0.149), "{shift:?}");
        // Chrome truncates a 35.999px line to 35.984 (its 1/64px unit).
        let mut glyph = web_glyph([0.0; 4], 0);
        glyph.text = Some(TextLine {
            size: 27.0,
            line_height: Some(35.9991),
            ascent: 27.0,
            descent: 0.0,
            baseline: None,
            run: 0,
        });
        assert!(close(
            baseline_shift(&glyph, Some([1.0, 0.0])).unwrap(),
            -0.4922
        ));
        assert!(baseline_shift(&glyph, None).is_none());
        assert!(baseline_shift(&gpui_glyph([0.0; 4]), Some([1.0, 0.0])).is_none());
    }

    #[test]
    fn reading_order_is_lines_then_icons() {
        let mut icon = gpui_glyph([50.0, 0.0, 10.0, 10.0]);
        icon.glyph = false;
        icon.what = "icon".into();
        let mut ink = vec![
            icon,
            web_glyph([0.0, 20.0, 5.0, 8.0], 0),
            web_glyph([10.0, 1.0, 5.0, 8.0], 0),
            web_glyph([0.0, 0.0, 5.0, 10.0], 0),
        ];
        for (k, i) in ink.iter_mut().enumerate() {
            i.what = format!("{k}");
        }
        let order: Vec<&str> = reading_order(&ink)
            .iter()
            .map(|i| i.what.as_str())
            .collect();
        assert_eq!(order, ["3", "2", "1", "0"]);

        // A hint centered beside a label and a description, overlapping
        // the label's line by a pixel and a half, reads after the label on
        // either side of a whole pixel.
        for label_bottom in [23.5, 22.84] {
            let mut ink = vec![
                web_glyph([10.0, 12.5, 6.0, label_bottom - 12.5], 0),
                web_glyph([0.0, 22.5, 6.0, 9.0], 1),
            ];
            ink[0].what = "label".into();
            ink[1].what = "hint".into();
            let order: Vec<&str> = reading_order(&ink)
                .iter()
                .map(|i| i.what.as_str())
                .collect();
            assert_eq!(order, ["label", "hint"], "label bottom {label_bottom}");
        }
    }

    #[test]
    fn colors_compare_premultiplied() {
        let differs = |web: Option<&str>, gpui: Option<&str>| {
            let mut findings = Vec::new();
            color(&mut findings, "c", web, gpui);
            !findings.is_empty()
        };
        assert!(!differs(Some("#FF000001"), Some("#0000FF01")), "faint");
        assert!(!differs(Some("#FF0000FF"), Some("#FE0000FF")));
        assert!(differs(Some("#FF0000FF"), Some("#FC0000FF")));
        assert!(differs(Some("#FF0000FF"), None));
        assert!(!differs(None, None));
    }

    #[test]
    fn group_border_blends_over_the_background_then_fades() {
        let blended = |border| group_border(Some(border), Some("#FFFFFF80"), 0.5);
        assert_eq!(blended("#00000080").as_deref(), Some("#00000080"));
        // 0x40 is 0.251: half of it shows black, the rest white.
        assert_eq!(blended("#00000040").as_deref(), Some("#7F7F7F80"));
        assert_eq!(group_border(None, Some("#FFFFFF80"), 0.5), None);
    }

    fn paint_box() -> PaintBox {
        PaintBox {
            rect: [0.0, 0.0, 40.0, 20.0],
            background: Some("#FFFFFFFF".into()),
            gradient: None,
            border: [1.0; 4],
            border_color: Some("#000000FF".into()),
            radii: [4.0; 4],
            what: "<div>".into(),
            opacity: None,
        }
    }

    type Change<T> = (&'static str, fn(&mut T));

    #[test]
    fn compare_box_finds_each_difference() {
        let same = paint_box();
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        let mut near = same.clone();
        near.rect[0] += 0.4;
        compare_box(
            &mut findings,
            &mut notes,
            &no_runs(),
            Shown::NONE,
            &same,
            &near,
            None,
        );
        assert!(findings.is_empty(), "{findings:?}");
        let changes: [Change<PaintBox>; 9] = [
            ("box <div> x", |b| b.rect[0] += 1.0),
            ("box <div> y", |b| b.rect[1] += 1.0),
            ("box <div> width", |b| b.rect[2] += 1.0),
            ("box <div> height", |b| b.rect[3] += 1.0),
            ("box <div> background", |b| {
                b.background = Some("#FF0000FF".into())
            }),
            ("box <div> gradient", |b| b.gradient = Some("linear".into())),
            ("box <div> border-top width", |b| b.border[0] = 2.0),
            ("box <div> border color", |b| {
                b.border_color = Some("#FF0000FF".into())
            }),
            ("box <div> top-left radius", |b| b.radii[0] = 6.0),
        ];
        for (what, change) in changes {
            let mut gpui = same.clone();
            change(&mut gpui);
            let mut findings = Vec::new();
            compare_box(
                &mut findings,
                &mut Vec::new(),
                &no_runs(),
                Shown::NONE,
                &same,
                &gpui,
                None,
            );
            assert_eq!(findings.len(), 1, "{what}: {findings:?}");
            assert!(findings[0].starts_with(what), "{what}: {findings:?}");
        }
    }

    #[test]
    fn a_faded_border_may_come_pre_blended() {
        let web = PaintBox {
            background: Some("#FFFFFF80".into()),
            border_color: Some("#00000040".into()),
            opacity: Some(0.5),
            ..paint_box()
        };
        let gpui = PaintBox {
            border_color: Some("#80808080".into()),
            ..web.clone()
        };
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        compare_box(
            &mut findings,
            &mut notes,
            &no_runs(),
            Shown::NONE,
            &web,
            &gpui,
            None,
        );
        assert!(findings.is_empty(), "{findings:?}");
        assert!(notes[0].contains("pre-blended"), "{notes:?}");
    }

    #[test]
    fn a_faded_mark_may_paint_what_chrome_shows() {
        let ink = |color: &str| Ink {
            rect: [0.0, 0.0, 10.0, 10.0],
            color: color.into(),
            what: "<svg> icon".into(),
            text: None,
            glyph: false,
            covered: false,
        };
        // A check drawn over a fill: the fill around it, the mark within.
        let mut shot = RgbaImage::from_pixel(400, 400, Rgba([0x80, 0x90, 0xF0, 0xFF]));
        shot.put_pixel(10, 10, Rgba([0xF8, 0xFA, 0xFC, 0xFF]));
        let shows = Shown {
            shot: Some(&shot),
            origin: [0.0, 0.0],
        };
        let check = |web: &str, gpui: &str| {
            let (mut findings, mut notes) = (Vec::new(), Vec::new());
            let (web, gpui) = ([ink(web)], [ink(gpui)]);
            compare_ink(
                &mut findings,
                &mut notes,
                &no_runs(),
                shows,
                &web,
                &gpui,
                None,
            );
            (findings, notes)
        };
        let (findings, notes) = check("#FFFFFF80", "#F8FAFCFF");
        assert!(findings.is_empty(), "{findings:?}");
        assert!(notes[0].contains("what Chrome shows"), "{notes:?}");
        // Opaque on the web side, or not what Chrome shows: a difference.
        assert!(!check("#FFFFFFFF", "#F8FAFCFF").0.is_empty());
        assert!(!check("#FFFFFF80", "#E0E0E0FF").0.is_empty());
    }
    #[test]
    fn a_box_in_a_faded_group_may_paint_what_chrome_shows() {
        let web = PaintBox {
            background: Some("#FFFFFF80".into()),
            opacity: Some(0.5),
            ..paint_box()
        };
        let gpui = PaintBox {
            background: Some("#F8FAFBFF".into()),
            ..web.clone()
        };
        let page = |c: [u8; 4]| RgbaImage::from_pixel(400, 400, Rgba(c));
        let (shot, other) = (
            page([0xF8, 0xFA, 0xFC, 0xFF]),
            page([0xE0, 0xE0, 0xE0, 0xFF]),
        );
        let shows = Shown {
            shot: Some(&shot),
            origin: [0.0, 0.0],
        };
        let elsewhere = Shown {
            shot: Some(&other),
            ..shows
        };
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        compare_box(
            &mut findings,
            &mut notes,
            &no_runs(),
            shows,
            &web,
            &gpui,
            None,
        );
        assert!(findings.is_empty(), "{findings:?}");
        assert!(notes[0].contains("what Chrome shows"), "{notes:?}");

        // Not what Chrome shows, or not in a faded group: a difference.
        let unfaded = PaintBox {
            opacity: None,
            ..web.clone()
        };
        for (web, seen) in [(&web, elsewhere), (&unfaded, shows)] {
            let mut findings = Vec::new();
            compare_box(
                &mut findings,
                &mut Vec::new(),
                &no_runs(),
                seen,
                web,
                &gpui,
                None,
            );
            assert!(
                findings[0].starts_with("box <div> background"),
                "{findings:?}"
            );
        }
    }

    fn shadow() -> PaintShadow {
        PaintShadow {
            cast: [0.0, 0.0, 40.0, 20.0],
            radii: [4.0; 4],
            element_radii: None,
            blur: 8.0,
            color: "#00000040".into(),
            inset: false,
            what: "<div>".into(),
        }
    }

    #[test]
    fn compare_shadow_finds_each_difference() {
        let same = shadow();
        let mut findings = Vec::new();
        compare_shadow(
            &mut findings,
            &mut Vec::new(),
            &no_runs(),
            &same,
            &same.clone(),
        );
        assert!(findings.is_empty(), "{findings:?}");
        let changes: [Change<PaintShadow>; 8] = [
            ("shadow <div> cast shape x", |s| s.cast[0] += 1.0),
            ("shadow <div> cast shape y", |s| s.cast[1] += 1.0),
            ("shadow <div> cast shape width", |s| s.cast[2] += 1.0),
            ("shadow <div> cast shape height", |s| s.cast[3] += 1.0),
            ("shadow <div> blur", |s| s.blur += 1.0),
            ("shadow <div> color", |s| s.color = "#FF000040".into()),
            ("shadow <div> inset", |s| s.inset = true),
            ("shadow <div> radii", |s| s.radii = [6.0; 4]),
        ];
        for (what, change) in changes {
            let mut gpui = same.clone();
            change(&mut gpui);
            let mut findings = Vec::new();
            compare_shadow(&mut findings, &mut Vec::new(), &no_runs(), &same, &gpui);
            assert_eq!(findings.len(), 1, "{what}: {findings:?}");
            assert!(findings[0].starts_with(what), "{what}: {findings:?}");
        }
        // GPUI keeps the box's radii where CSS grows them by the spread.
        let web = PaintShadow {
            radii: [6.0; 4],
            element_radii: Some([4.0; 4]),
            ..shadow()
        };
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        compare_shadow(&mut findings, &mut notes, &no_runs(), &web, &shadow());
        assert!(findings.is_empty() && notes.len() == 1, "{findings:?}");
    }

    #[test]
    fn compare_ink_finds_each_difference() {
        let web = [
            web_glyph([0.0, 0.0, 6.0, 8.0], 0),
            web_glyph([7.0, 0.0, 6.0, 8.0], 0),
        ];
        let gpui = [
            gpui_glyph([0.0, 0.0, 6.0, 8.0]),
            gpui_glyph([7.0, 0.0, 6.0, 8.0]),
        ];
        let check = |gpui: &[Ink]| {
            let mut findings = Vec::new();
            compare_ink(
                &mut findings,
                &mut Vec::new(),
                &no_runs(),
                Shown::NONE,
                &web,
                gpui,
                None,
            );
            findings
        };
        assert!(check(&gpui).is_empty());
        let changes: [Change<Vec<Ink>>; 6] = [
            ("glyph 'x' ink left", |g| {
                g[1].rect[0] -= 1.0;
                g[1].rect[2] += 1.0;
            }),
            ("glyph 'x' ink top", |g| {
                g[1].rect[1] += 1.0;
                g[1].rect[3] -= 1.0;
            }),
            ("glyph 'x' ink right", |g| g[1].rect[2] += 1.0),
            ("glyph 'x' ink bottom", |g| g[1].rect[3] += 1.0),
            ("glyph 'x' color", |g| g[1].color = "#FF0000FF".into()),
            ("ink count", |g| g.push(gpui_glyph([20.0, 0.0, 6.0, 8.0]))),
        ];
        for (what, change) in changes {
            let mut changed = gpui.to_vec();
            change(&mut changed);
            let findings = check(&changed);
            assert_eq!(findings.len(), 1, "{what}: {findings:?}");
            assert!(findings[0].starts_with(what), "{what}: {findings:?}");
        }
    }

    /// A white 20 by 20 screenshot with a black square from `left`.
    fn square(left: u32) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(20, 20, Rgba([255; 4]));
        for y in 5..15 {
            for x in left..left + 10 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        img
    }

    fn pixels(
        gpui: &RgbaImage,
        glyphs: &[[f32; 4]],
        moved: &[([f32; 4], [i64; 2])],
        fuzzy: Option<[f32; 4]>,
    ) -> PixelDiff {
        let out =
            std::env::temp_dir().join(format!("astryx-parity-diff-{}.png", std::process::id()));
        let diff = pixel_diff(&square(5), gpui, &out, glyphs, moved, fuzzy).unwrap();
        let _ = fs::remove_file(out);
        diff
    }

    #[test]
    fn reframe_moves_a_screenshot_to_another_origin() {
        let mut shot = RgbaImage::from_pixel(8, 4, Rgba([255; 4]));
        shot.put_pixel(4, 2, Rgba([0, 0, 0, 255]));
        // Starting a CSS pixel further left moves content right by SCALE.
        let moved = reframe(&shot, [-2.0, 0.0], [-3.0, 0.0], (10, 4));
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "2")]
        let x = 4 + SCALE as u32;
        assert_eq!(*moved.get_pixel(x, 2), Rgba([0, 0, 0, 255]));
        assert_eq!(*moved.get_pixel(4, 2), Rgba([255; 4]));
        assert_eq!(
            *moved.get_pixel(0, 0),
            Rgba([255; 4]),
            "filled from the margin"
        );
    }

    #[test]
    fn pixel_diff_counts_what_moves_beyond_a_device_pixel() {
        assert_eq!(pixels(&square(5), &[], &[], None).pixels, 0);
        assert_eq!(pixels(&square(6), &[], &[], None).pixels, 0, "antialiasing");
        let moved = pixels(&square(7), &[], &[], None);
        // Each edge's column and the one beside it, but for the corners a
        // device pixel up or down matches.
        assert_eq!((moved.pixels, moved.max_delta), (36, 255));
        assert_eq!(moved.bounds, Some([5, 5, 17, 15]));

        let whole = [0.0, 0.0, 20.0, 20.0];
        assert_eq!(pixels(&square(7), &[whole], &[], None).pixels, 0, "glyphs");
        assert_eq!(
            pixels(&square(7), &[], &[(whole, [2, SHIFT])], None).pixels,
            0,
            "text rounding"
        );
        let mut lower = RgbaImage::from_pixel(20, 20, Rgba([255; 4]));
        for y in 7..17 {
            for x in 5..15 {
                lower.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        assert!(pixels(&lower, &[], &[], None).pixels > 0);
        assert_eq!(
            pixels(&lower, &[], &[(whole, [SHIFT, 2])], None).pixels,
            0,
            "a box moved onto Chrome's baseline"
        );
        let fuzzy = pixels(&square(7), &[], &[], Some([0.0, 0.0, 10.0, 20.0]));
        assert_eq!((fuzzy.inside.pixels, fuzzy.outside.pixels), (18, 18));

        let mut blank = square(5);
        for p in blank.pixels_mut() {
            *p = Rgba([255; 4]);
        }
        assert_eq!(pixels(&blank, &[], &[], None).pixels, 100);
    }
}
