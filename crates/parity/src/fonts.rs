//! Which fonts GPUI really drew with. A pass-through platform text system
//! records each font GPUI resolves and the fonts of each line it shapes.

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

use gpui_astryx::{
    Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, GlyphId, Hsla, LineLayout,
    MissingGlyphSink, Pixels, PlatformTextSystem, RenderGlyphParams, Result, Size,
    TextRenderingMode,
};
use serde_json::{Map, Value};

pub(crate) struct RecordingTextSystem {
    inner: Arc<dyn PlatformTextSystem>,
    families: Mutex<HashMap<FontId, String>>,
    /// The fonts of the last shaping of each text, with their share of it
    /// in bytes.
    lines: Mutex<HashMap<String, Vec<(FontId, usize)>>>,
}

impl RecordingTextSystem {
    pub(crate) fn new(inner: Arc<dyn PlatformTextSystem>) -> Self {
        Self {
            inner,
            families: Mutex::default(),
            lines: Mutex::default(),
        }
    }

    /// The fonts drawing `texts`, each with its count of visible
    /// characters, and each font's ascent and descent per em.
    pub(crate) fn fonts_of<'a>(
        &self,
        texts: impl IntoIterator<Item = &'a str>,
    ) -> (BTreeMap<String, u32>, BTreeMap<String, [f32; 2]>) {
        let lines = self.lines.lock().expect("lines");
        let families = self.families.lock().expect("families");
        let mut counts = BTreeMap::new();
        let mut metrics = BTreeMap::new();
        for text in texts {
            let Some(runs) = lines.get(text) else {
                continue;
            };
            let mut start = 0;
            for &(id, len) in runs {
                let run = text.get(start..start + len).unwrap_or_default();
                start += len;
                let visible = run.chars().filter(|c| !c.is_whitespace()).count();
                let family = families
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| format!("{id:?}"));
                *counts.entry(family.clone()).or_insert(0) += visible as u32;
                metrics.entry(family).or_insert_with(|| {
                    let m = self.inner.font_metrics(id);
                    let em = m.units_per_em as f32;
                    [m.ascent / em, m.descent.abs() / em]
                });
            }
        }
        (counts, metrics)
    }
}

impl PlatformTextSystem for RecordingTextSystem {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.inner.add_fonts(fonts)
    }

    fn set_missing_glyph_sink(&self, sink: Option<Arc<dyn MissingGlyphSink>>) {
        self.inner.set_missing_glyph_sink(sink);
    }

    fn all_font_names(&self) -> Vec<String> {
        self.inner.all_font_names()
    }

    fn font_id(&self, descriptor: &Font) -> Result<FontId> {
        let id = self.inner.font_id(descriptor)?;
        self.families
            .lock()
            .expect("families")
            .entry(id)
            .or_insert_with(|| descriptor.family.to_string());
        Ok(id)
    }

    fn prewarm_fonts(&self, font_ids: &[FontId]) {
        self.inner.prewarm_fonts(font_ids);
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.inner.font_metrics(font_id)
    }

    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Bounds<f32>> {
        self.inner.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Size<f32>> {
        self.inner.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.inner.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        self.inner.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        self.inner.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        self.lines.lock().expect("lines").insert(
            text.to_owned(),
            runs.iter().map(|r| (r.font_id, r.len)).collect(),
        );
        self.inner.layout_line(text, font_size, runs)
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.inner.recommended_rendering_mode(font_id, font_size)
    }

    fn glyph_dilation_for_color(&self, color: Hsla) -> u8 {
        self.inner.glyph_dilation_for_color(color)
    }
}

/// The text a case draws: its `label` props and text children, nested ones
/// included.
pub(crate) fn case_texts(props: &Map<String, Value>, children: Option<&Value>) -> Vec<String> {
    let mut texts = Vec::new();
    if let Some(Value::String(label)) = props.get("label") {
        texts.push(label.clone());
    }
    let mut stack: Vec<&Value> = children.into_iter().collect();
    while let Some(value) = stack.pop() {
        match value {
            Value::String(text) => texts.push(text.clone()),
            Value::Array(list) => stack.extend(list),
            Value::Object(child) => {
                if let Some(Value::Object(props)) = child.get("props")
                    && let Some(Value::String(label)) = props.get("label")
                {
                    texts.push(label.clone());
                }
                stack.extend(child.get("children"));
            }
            _ => {}
        }
    }
    texts
}
