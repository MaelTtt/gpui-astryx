//! The parity format both renderers write: what one case paints, in CSS
//! pixels relative to the case's top-left corner, colors as `#RRGGBBAA` with
//! opacity folded into the alpha. `tools/parity-web/extract.js` writes it for
//! Astryx web; `render.rs` writes it from GPUI's scene.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `parity/cases/<component>.json`: the cases both renderers draw.
#[derive(Debug, Deserialize)]
pub(crate) struct CaseFile {
    /// The Astryx export name, such as `Button`.
    pub component: String,
    pub cases: Vec<Case>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Case {
    pub name: String,
    /// Astryx web props, by their web names.
    #[serde(default)]
    pub props: Map<String, Value>,
    /// Children: text, or `{"component", "props", "children"}` objects
    /// (one or a list) for components that hold other components.
    #[serde(default)]
    pub children: Option<Value>,
    /// A fixed width for the case, for components that fill their container.
    #[serde(default)]
    pub width: Option<f32>,
    #[serde(default)]
    pub state: Option<State>,
    /// Keys pressed after the state is applied, by their web names (only
    /// `Escape` for now), such as to dismiss a hint focus opens.
    #[serde(default)]
    pub keys: Vec<String>,
    /// Captured with `prefers-reduced-motion: reduce` (GPUI: Base's reduced
    /// motion); otherwise both sides allow motion.
    #[serde(default, rename = "reducedMotion")]
    pub reduced_motion: bool,
    /// More differing screenshot pixels than the default allows, and why.
    #[serde(default)]
    pub fuzzy: Option<Fuzzy>,
}

/// A case's declared screenshot difference, as a web-platform-tests reftest
/// declares `fuzzy` (`maxDifference`, `totalPixels`), and where it lies.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Fuzzy {
    /// Differing screenshot pixels allowed inside `rect`.
    pub pixels: u32,
    /// The largest channel difference each of them may have.
    pub max_delta: u8,
    /// `[x, y, width, height]` in CSS pixels from the case's top-left
    /// corner. Outside it the undeclared budget holds.
    pub rect: [f32; 4],
    pub reason: String,
}

/// An interaction state the case is captured in.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    Hover,
    Pressed,
    /// Keyboard focus, so focus rings show.
    Focus,
}

/// One renderer's capture of every case under one theme and mode.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Capture {
    pub component: String,
    pub theme: String,
    pub mode: String,
    /// Room around each case in its screenshot.
    pub margin: f32,
    pub cases: Vec<CasePaint>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CasePaint {
    #[serde(default)]
    pub name: String,
    pub size: [f32; 2],
    pub boxes: Vec<PaintBox>,
    pub shadows: Vec<PaintShadow>,
    /// Glyphs and icons: the pixels a rasterizer inks.
    pub ink: Vec<Ink>,
    /// Each text element's unrounded width (web only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<RunWidth>,
    /// Paint the capture saw but could not measure; a case with warnings
    /// cannot pass.
    #[serde(default)]
    pub warnings: Vec<String>,
    /// Font families the browser used, by glyph count (web only).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fonts: BTreeMap<String, u32>,
    /// Ascent and descent per em of each font GPUI used (GPUI only).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub font_metrics: BTreeMap<String, [f32; 2]>,
    pub shot: String,
}

/// A text element's advance width as the browser laid it out: its widest
/// line, before any rounding.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(crate) struct RunWidth {
    /// The `TextLine::run` it measures.
    pub run: u32,
    pub width: f32,
}

/// A filled or bordered rectangle.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaintBox {
    pub rect: [f32; 4],
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<String>,
    /// Top, right, bottom, left.
    pub border: [f32; 4],
    pub border_color: Option<String>,
    /// Top-left, top-right, bottom-right, bottom-left, after CSS's overlap
    /// scaling.
    pub radii: [f32; 4],
    pub what: String,
    /// The opacity folded into the colors when below 1, written by the web
    /// side only: GPUI has no group opacity to report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaintShadow {
    /// The shape the shadow is cast from: the box moved by the offset and
    /// grown by the spread (an inset shadow's hole).
    pub cast: [f32; 4],
    pub radii: [f32; 4],
    /// The casting box's own radii (web only): GPUI does not grow radii with
    /// the spread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_radii: Option<[f32; 4]>,
    /// The CSS blur radius (twice the Gaussian's standard deviation).
    pub blur: f32,
    pub color: String,
    pub inset: bool,
    pub what: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Ink {
    pub rect: [f32; 4],
    pub color: String,
    pub what: String,
    /// The line a glyph sits on (web only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<TextLine>,
    /// A glyph sprite (GPUI only; the web side marks glyphs with `text`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub glyph: bool,
}

impl Ink {
    /// Text, as opposed to an icon or image.
    pub(crate) fn is_glyph(&self) -> bool {
        self.glyph || self.text.is_some()
    }
}

/// A glyph's font size and line, in CSS pixels, as the browser laid it out.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TextLine {
    pub size: f32,
    /// None for `line-height: normal`.
    pub line_height: Option<f32>,
    /// The font's ascent and descent as the browser rounded them.
    pub ascent: f32,
    pub descent: f32,
    /// Which text element the glyph belongs to, numbered within its case.
    #[serde(default)]
    pub run: u32,
}

/// CSS shrinks all radii by one factor when adjacent radii overlap; GPUI's
/// shader clamps them. Both sides go through this so they compare.
pub(crate) fn normalize_radii(r: [f32; 4], w: f32, h: f32) -> [f32; 4] {
    let ratio = |side: f32, a: f32, b: f32| {
        if a + b > 0.0 {
            side / (a + b)
        } else {
            f32::INFINITY
        }
    };
    let f = 1f32
        .min(ratio(w, r[0], r[1]))
        .min(ratio(w, r[3], r[2]))
        .min(ratio(h, r[0], r[3]))
        .min(ratio(h, r[1], r[2]));
    r.map(|v| round2(v * f))
}

pub(crate) fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

pub(crate) fn hex(rgba: gpui_kit::Rgba) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        b(rgba.r),
        b(rgba.g),
        b(rgba.b),
        b(rgba.a)
    )
}

pub(crate) fn parse_hex(color: &str) -> Option<[u8; 4]> {
    let h = color.strip_prefix('#')?;
    if h.len() != 8 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?])
}
