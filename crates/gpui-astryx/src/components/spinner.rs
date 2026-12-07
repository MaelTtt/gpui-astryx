use std::{
    f32::consts::PI,
    time::{Duration, Instant},
};

use gpui::{
    App, ElementId, FontWeight, Global, Hsla, InteractiveElement as _, IntoElement, LineCap,
    LineJoin, ParentElement as _, PathBuilder, PathStyle, Pixels, Point, Refineable as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StrokeOptions,
    StyleRefinement, Styled, Window, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::{
    components::{Text, astryx_values},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The share of the ring the arc covers, from Astryx's `spinnerRotor.ts`.
const ARC_FRACTION: f32 = 0.375;
/// One turn under reduced motion, from `spinnerRotor.ts`.
const REDUCED_TURN: Duration = Duration::from_secs(3);

/// The size of a [`Spinner`]: the ring's diameter, 10, 14, 18 or 28 pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerSize {
    Sm,
    #[default]
    Md,
    Lg,
    Xl,
}

astryx_values!(SpinnerSize { Sm => "sm", Md => "md", Lg => "lg", Xl => "xl" });

impl SpinnerSize {
    /// The ring's diameter and stroke width, from Astryx's `Spinner.tsx`.
    fn geometry(self) -> (f32, f32) {
        match self {
            Self::Sm => (10.0, 2.0),
            Self::Md => (14.0, 3.0),
            Self::Lg => (18.0, 3.0),
            Self::Xl => (28.0, 4.0),
        }
    }
}

/// The colors of a [`Spinner`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerShade {
    /// The accent color on the track.
    #[default]
    Default,
    /// Secondary text color on the track, for inline use in lists.
    Subtle,
    /// White on a dark or accent backdrop, over a faint white track.
    OnMedia,
    /// The text color around it, over a faint track of the same color: for
    /// a spinner inside a colored control.
    Inherit,
}

astryx_values!(SpinnerShade { Default => "default", Subtle => "subtle", OnMedia => "onMedia", Inherit => "inherit" });

/// When every spinner's turn starts, so all of them turn together, as
/// Astryx starts each rotor's animation at the document timeline's zero.
struct SpinnerEpoch(Instant);

impl Global for SpinnerEpoch {}

/// An Astryx spinner: an arc turning on a ring, for a wait of unknown
/// length, with an optional label below it.
///
/// It turns once per the theme's slow duration, or once every three seconds
/// under reduced motion. Assistive technology reads it as a progress
/// indicator named by its label, or "Loading".
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: SpinnerSize,
    shade: SpinnerShade,
    label: Option<SharedString>,
    accessible_label: Option<SharedString>,
    decorative: bool,
    style: StyleRefinement,
}

impl Spinner {
    /// A spinner; `id` carries its accessible name.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: SpinnerSize::default(),
            shade: SpinnerShade::default(),
            label: None,
            accessible_label: None,
            decorative: false,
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

    /// Bold text below the ring, which also names the spinner.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The accessible name, in place of the label or "Loading" (Astryx's
    /// `aria-label`).
    #[must_use]
    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessible_label = Some(label.into());
        self
    }

    /// Hide it from assistive technology, for a control that reports its
    /// own busy state (Astryx's `aria-hidden` inside a composing component).
    #[must_use]
    pub(crate) fn decorative(mut self) -> Self {
        self.decorative = true;
        self
    }

    /// The box the ring is drawn in: its diameter plus a stroke width on
    /// each side.
    pub(crate) fn box_size(size: SpinnerSize) -> f32 {
        let (diameter, stroke) = size.geometry();
        diameter + 2.0 * stroke
    }
}

impl Styled for Spinner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The arc's turn, in radians, `elapsed` after the epoch.
fn turn_angle(elapsed: Duration, turn: Duration) -> f32 {
    let turn = turn.as_nanos().max(1);
    (elapsed.as_nanos() % turn) as f32 / turn as f32 * 2.0 * PI
}

fn stroke(width: f32) -> PathBuilder {
    PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
    }))
}

/// Paints the track and the arc in `bounds`, the arc starting at the top
/// turned clockwise by `angle`.
fn paint_ring(
    bounds: gpui::Bounds<Pixels>,
    (diameter, width): (f32, f32),
    angle: f32,
    (arc, track): (Hsla, Hsla),
    window: &mut Window,
) {
    let center = bounds.center();
    let radius = diameter / 2.0;
    let radii = Point::new(px(radius), px(radius));
    let at = |a: f32| {
        point(
            center.x + px(radius * a.cos()),
            center.y + px(radius * a.sin()),
        )
    };
    let top = -PI / 2.0;

    if track.a > 0.0 {
        let mut path = stroke(width);
        path.move_to(at(top));
        path.arc_to(radii, px(0.0), false, true, at(top + PI));
        path.arc_to(radii, px(0.0), false, true, at(top));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, track);
        }
    }
    let start = top + angle;
    let mut path = stroke(width);
    path.move_to(at(start));
    path.arc_to(
        radii,
        px(0.0),
        false,
        true,
        at(start + ARC_FRACTION * 2.0 * PI),
    );
    if let Ok(path) = path.build() {
        window.paint_path(path, arc);
    }
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        let now = cx.background_executor().now();
        if !cx.has_global::<SpinnerEpoch>() {
            cx.set_global(SpinnerEpoch(now));
        }
        let turn = if cx.reduce_motion() {
            REDUCED_TURN
        } else {
            t.motion.duration.slow_min
        };
        let angle = turn_angle(now - cx.global::<SpinnerEpoch>().0, turn);
        window.request_animation_frame();

        let geometry = self.size.geometry();
        let side = Self::box_size(self.size);
        let shade = self.shade;
        let (arc, track, track_opacity) = match shade {
            SpinnerShade::Default => (Some(c.accent), Some(c.track), 1.0),
            SpinnerShade::Subtle => (Some(c.text_secondary), Some(c.track), 1.0),
            SpinnerShade::OnMedia => (Some(c.on_dark), Some(c.on_dark), 77.0 / 255.0),
            SpinnerShade::Inherit => (None, None, 0.3),
        };
        let accessible = self
            .accessible_label
            .or_else(|| self.label.clone())
            .unwrap_or_else(|| "Loading".into());
        let bold = FontWeight(t.font.weight.bold);
        let style = self.style;

        let ring = div()
            .id(self.id)
            .when(!self.decorative, |this| {
                this.role(Role::ProgressIndicator).aria_label(accessible)
            })
            .flex_none()
            .size(px(side))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        // `currentColor` for the inherit shade.
                        let inherited = window.text_style().color;
                        let arc = arc.map_or(inherited, |c| c.hsla());
                        let mut track = track.map_or(inherited, |c| c.hsla());
                        track.a *= track_opacity;
                        paint_ring(bounds, geometry, angle, (arc, track), window);
                    },
                )
                .size_full(),
            );

        match self.label {
            None => ring
                .map(|mut this| {
                    this.style().refine(&style);
                    this
                })
                .into_any_element(),
            Some(label) => div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(t.space.s2))
                .child(ring)
                .child(Text::new(label).weight(bold))
                .map(|mut this| {
                    this.style().refine(&style);
                    this
                })
                .into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinner_builder() {
        let spinner = Spinner::new("s")
            .size(SpinnerSize::Xl)
            .shade(SpinnerShade::OnMedia)
            .label("Loading files")
            .accessible_label("Fetching");
        assert_eq!(spinner.size, SpinnerSize::Xl);
        assert_eq!(spinner.shade, SpinnerShade::OnMedia);
        assert_eq!(spinner.label.as_deref(), Some("Loading files"));
        assert_eq!(spinner.accessible_label.as_deref(), Some("Fetching"));
        // xl draws a 28px ring in a 36px box.
        assert_eq!(Spinner::box_size(SpinnerSize::Xl), 36.0);
    }

    #[test]
    fn the_arc_turns_once_per_turn() {
        let turn = Duration::from_millis(800);
        assert_eq!(turn_angle(Duration::ZERO, turn), 0.0);
        assert!((turn_angle(Duration::from_millis(200), turn) - PI / 2.0).abs() < 1e-5);
        assert!((turn_angle(Duration::from_millis(1000), turn) - PI / 2.0).abs() < 1e-5);
    }
}
