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

/// A shaped line: its text and the fonts of its runs, each with its share of
/// the text in bytes.
type Shaped = (String, Vec<(FontId, usize)>);

pub(crate) struct RecordingTextSystem {
    inner: Arc<dyn PlatformTextSystem>,
    families: Mutex<HashMap<FontId, String>>,
    /// The lines shaped since `start_recording`.
    recorded: Mutex<Vec<Shaped>>,
}

impl RecordingTextSystem {
    pub(crate) fn new(inner: Arc<dyn PlatformTextSystem>) -> Self {
        Self {
            inner,
            families: Mutex::default(),
            recorded: Mutex::default(),
        }
    }

    /// Forgets the lines shaped so far. GPUI shapes a line only when its
    /// window's layout cache misses, so a caller records a case by drawing
    /// a frame without it first.
    pub(crate) fn start_recording(&self) {
        self.recorded.lock().expect("recorded").clear();
    }

    /// The fonts of the lines shaped since `start_recording`, each with its
    /// count of visible characters, and each font's ascent and descent per
    /// em.
    pub(crate) fn recorded_fonts(&self) -> (BTreeMap<String, u32>, BTreeMap<String, [f32; 2]>) {
        let recorded = self.recorded.lock().expect("recorded");
        let families = self.families.lock().expect("families");
        let mut counts = BTreeMap::new();
        let mut metrics = BTreeMap::new();
        for (text, runs) in recorded.iter() {
            let mut start = 0;
            for &(id, len) in runs {
                let run = text.get(start..start + len).unwrap_or_default();
                start += len;
                let visible = run.chars().filter(|c| !c.is_whitespace()).count();
                if visible == 0 {
                    continue;
                }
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
        self.recorded.lock().expect("recorded").push((
            text.to_owned(),
            runs.iter().map(|r| (r.font_id, r.len)).collect(),
        ));
        self.inner.layout_line(text, font_size, runs)
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.inner.recommended_rendering_mode(font_id, font_size)
    }

    fn glyph_dilation_for_color(&self, color: Hsla) -> u8 {
        self.inner.glyph_dilation_for_color(color)
    }
}
