use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ElementId, FontWeight, Global, Hsla, IntoElement, LineCap, LineJoin,
    ParentElement, PathBuilder, PathStyle, Pixels, Point, Refineable as _, RenderOnce,
    SharedString, StrokeOptions, StyleRefinement, Styled, Window, canvas, div, point, px,
};

use crate::{
    components::{Text, astryx_values},
    i18n,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The share of the ring the turning arc covers (135°), from Astryx's
/// `Spinner.tsx` (`ARC_FRACTION`).
const ARC_FRACTION: f32 = 0.375;
/// One turn under reduced motion, from Astryx's `spinnerRotor.ts`: the ring
/// slows down but never stops, as a still ring reads as broken.
const REDUCED_TURN: Duration = Duration::from_secs(3);

/// The size of a [`Spinner`]: its ring's diameter and stroke width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerSize {
    /// A 10px ring.
    Sm,
    /// A 14px ring.
    #[default]
    Md,
    /// An 18px ring.
    Lg,
    /// A 28px ring.
    Xl,
}

astryx_values!(SpinnerSize { Sm => "sm", Md => "md", Lg => "lg", Xl => "xl" });

impl SpinnerSize {
    /// The ring's diameter and stroke width, from Astryx's `Spinner.tsx`
    /// (`SIZES`), which hard-codes them.
    fn ring(self) -> (f32, f32) {
        match self {
            Self::Sm => (10.0, 2.0),
            Self::Md => (14.0, 3.0),
            Self::Lg => (18.0, 3.0),
            Self::Xl => (28.0, 4.0),
        }
    }

    /// The box the ring is drawn in: the diameter and a stroke on each side.
    pub(crate) fn box_size(self) -> f32 {
        let (diameter, stroke) = self.ring();
        diameter + stroke * 2.0
    }
}

/// The colors of a [`Spinner`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerShade {
    /// The accent color, on light backgrounds.
    #[default]
    Default,
    /// White, on dark or accent backgrounds and media.
    OnMedia,
    /// The secondary text color, for inline use in lists.
    Subtle,
    /// The surrounding text color with a translucent track, inside colored
    /// elements such as buttons.
    Inherit,
}

astryx_values!(SpinnerShade { Default => "default", OnMedia => "onMedia", Subtle => "subtle", Inherit => "inherit" });

impl SpinnerShade {
    /// The opacity the track is drawn at, from Astryx's `TRACK_OPACITY`.
    pub(crate) fn track_opacity(self) -> f32 {
        match self {
            Self::Default | Self::Subtle => 1.0,
            Self::OnMedia => 77.0 / 255.0,
            Self::Inherit => 0.3,
        }
    }
}

/// Where every spinner's turn starts, so spinners shown at different times
/// turn in step, as Astryx pins each ring to the document timeline's origin.
struct SpinnerClock(Instant);

impl Global for SpinnerClock {}

/// An Astryx spinner: a ring with a turning arc, for work of unknown
/// duration. With a [`label`](Self::label), the label shows below it.
///
/// It is a progress indicator for assistive technology, named by its
/// [`aria_label`](Self::aria_label), else its label, else "Loading" in the
/// app's language.
///
/// ```no_run
/// # use gpui_astryx::*;
/// Spinner::new("loading").size(SpinnerSize::Lg).label("Loading…");
/// ```
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: SpinnerSize,
    shade: SpinnerShade,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    decorative: bool,
    /// Arc and track colors painted as they are, over the shade's.
    paint: Option<(Hsla, Hsla)>,
    style: StyleRefinement,
}

impl Spinner {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: SpinnerSize::default(),
            shade: SpinnerShade::default(),
            label: None,
            aria_label: None,
            decorative: false,
            paint: None,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn size(mut self, size: SpinnerSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn shade(mut self, shade: SpinnerShade) -> Self {
        self.shade = shade;
        self
    }

    /// Text shown below the ring, which also names it.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The name assistive technology reads, over the label.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Leave the ring out of the accessibility tree, for a component that
    /// owns the work it shows and says so itself (a loading [`Button`]).
    ///
    /// [`Button`]: crate::Button
    #[must_use]
    pub(crate) fn decorative(mut self) -> Self {
        self.decorative = true;
        self
    }

    /// Restart the shared spinner phase at zero (used by parity captures
    /// after advancing the headless clock past overlay entrance animations).
    #[doc(hidden)]
    pub fn reset_clock(cx: &mut App) {
        if cx.has_global::<SpinnerClock>() {
            cx.remove_global::<SpinnerClock>();
        }
    }

    /// Paint the arc and the track in these colors, the track's opacity
    /// already applied: for a component that works out what a faded group
    /// shows (a disabled loading [`Button`]).
    ///
    /// [`Button`]: crate::Button
    #[must_use]
    pub(crate) fn paint(mut self, arc: Hsla, track: Hsla) -> Self {
        self.paint = Some((arc, track));
        self
    }
}

impl Styled for Spinner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = self
            .aria_label
            .clone()
            .or_else(|| self.label.clone())
            .unwrap_or_else(|| i18n::translate(cx, "@astryx.spinner.loading", &[]));
        let degrees = turn(window, cx);
        let t = cx.tokens();
        let c = &t.color;
        // `None` paints the surrounding text color, as `currentColor`.
        let (arc, track) = match self.shade {
            SpinnerShade::Default => (Some(c.accent), Some(c.track)),
            SpinnerShade::Subtle => (Some(c.text_secondary), Some(c.track)),
            SpinnerShade::OnMedia => (Some(c.on_dark), Some(c.on_dark)),
            SpinnerShade::Inherit => (None, None),
        };
        let (arc, track) = (arc.map(|c| c.hsla()), track.map(|c| c.hsla()));
        let track_opacity = self.shade.track_opacity();
        let paint = self.paint;
        let (diameter, stroke) = self.size.ring();
        let box_size = self.size.box_size();
        let style = self.style;

        let ring = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let current = window.text_style().color;
                let (arc, track) = paint.unwrap_or_else(|| {
                    let track = track.unwrap_or(current);
                    let track = Hsla {
                        a: track.a * track_opacity,
                        ..track
                    };
                    (arc.unwrap_or(current), track)
                });
                let ring = Ring {
                    bounds,
                    radius: diameter / 2.0,
                    stroke,
                };
                ring.paint(-90.0, 360.0, track, window);
                ring.paint(degrees - 90.0, 360.0 * ARC_FRACTION, arc, window);
            },
        )
        .flex_none()
        .size(px(box_size));
        let ring_box = |this: gpui::Div| this.flex().flex_none().size(px(box_size)).child(ring);
        let labelled = self.label.is_some();
        let spinner = if self.decorative {
            refined(ring_box(div()), (!labelled).then_some(&style)).into_any_element()
        } else {
            refined(
                gpui::base::Progress::new(self.id)
                    .indeterminate(true)
                    .accessibility_label(name)
                    .child(ring_box(div())),
                (!labelled).then_some(&style),
            )
            .into_any_element()
        };

        match self.label {
            None => spinner,
            Some(label) => refined(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(t.space.s2))
                    .child(spinner)
                    .child(Text::new(label).weight(FontWeight(t.font.weight.bold))),
                Some(&style),
            )
            .into_any_element(),
        }
    }
}

/// `element` with the caller's `style` over its own.
fn refined<E: Styled>(mut element: E, style: Option<&StyleRefinement>) -> E {
    if let Some(style) = style {
        element.style().refine(style);
    }
    element
}

/// How far the arc has turned, in degrees clockwise. It turns once per the
/// theme's `--duration-slow-min` (once in 3s under reduced motion) from the
/// first spinner's start, so every spinner shows the same angle.
fn turn(window: &mut Window, cx: &mut App) -> f32 {
    let now = cx.background_executor().now();
    let origin = match cx.try_global::<SpinnerClock>() {
        Some(clock) => clock.0,
        None => {
            cx.set_global(SpinnerClock(now));
            now
        }
    };
    let period = if cx.reduce_motion() {
        REDUCED_TURN
    } else {
        cx.tokens().motion.duration.slow_min
    };
    window.request_animation_frame();
    if period.is_zero() {
        return 0.0;
    }
    let elapsed = now.saturating_duration_since(origin);
    let phase = elapsed.as_nanos() % period.as_nanos();
    (phase as f64 / period.as_nanos() as f64 * 360.0) as f32
}

/// A ring centered in `bounds`.
struct Ring {
    bounds: Bounds<Pixels>,
    radius: f32,
    stroke: f32,
}

impl Ring {
    /// Strokes `sweep` degrees of the ring clockwise from `from` (0 is three
    /// o'clock) with round caps, as an SVG circle with a dash and
    /// `stroke-linecap: round`.
    fn paint(&self, from: f32, sweep: f32, color: Hsla, window: &mut Window) {
        if self.stroke <= 0.0 || self.radius <= 0.0 || color.a <= 0.0 {
            return;
        }
        let center = self.bounds.center();
        let at = |degrees: f32| -> Point<Pixels> {
            let (sin, cos) = degrees.to_radians().sin_cos();
            point(
                center.x + px(self.radius * cos),
                center.y + px(self.radius * sin),
            )
        };
        let mut path = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: self.stroke,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            miter_limit: 4.0,
        }));
        let radii = point(px(self.radius), px(self.radius));
        path.move_to(at(from));
        // An arc command spans at most half a turn here, so the large-arc
        // flag is never needed.
        let segments = (sweep / 180.0).ceil().max(1.0);
        let step = sweep / segments;
        for i in 1..=segments as u32 {
            path.arc_to(radii, px(0.0), false, true, at(from + step * i as f32));
        }
        if sweep >= 360.0 {
            path.close();
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::AstryxValue as _;

    #[test]
    fn spinner_builder() {
        let spinner = Spinner::new("loading")
            .size(SpinnerSize::Xl)
            .shade(SpinnerShade::Inherit)
            .label("Loading files")
            .aria_label("Loading your files");
        assert_eq!(spinner.size, SpinnerSize::Xl);
        assert_eq!(spinner.shade, SpinnerShade::Inherit);
        assert_eq!(spinner.label.as_deref(), Some("Loading files"));
        assert_eq!(spinner.aria_label.as_deref(), Some("Loading your files"));
    }

    #[test]
    fn spinner_boxes_hold_the_ring_and_its_stroke() {
        let boxes = SpinnerSize::ALL.iter().map(|s| s.box_size());
        assert_eq!(boxes.collect::<Vec<_>>(), [14.0, 20.0, 24.0, 36.0]);
    }
}
