//! Astryx's `Skeleton`: a pulsing placeholder for content still loading.

use std::time::Duration;

use astryx_tokens::{Component, Property, Tokens};
use gpui::{
    App, ElementId, IntoElement, Length, Pixels, RenderOnce, Styled as _, Window, div, px, relative,
};

use super::astryx_values;
use crate::theme::{ActiveTheme as _, ColorExt as _};

/// The wait before the pulse starts, so content that loads quickly never
/// flashes it, and the step between staggered skeletons (`DELAY_TIME` and
/// `STAGGER_TIME` in Astryx's `Skeleton.tsx`).
const DELAY: Duration = Duration::from_millis(1000);
const STAGGER: Duration = Duration::from_millis(100);
/// The resting opacity, and the pulse's ten held steps up from it to the
/// last (`skeletonFade` in `Skeleton.tsx`).
const REST: f32 = 0.25;
const STEP: f32 = 0.075;
const STEPS: u32 = 10;

/// The corner radius of a [`Skeleton`], on Astryx's radius scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SkeletonRadius {
    /// Sharp corners.
    None,
    /// `--radius-none`.
    Radius0,
    /// `--radius-inner`.
    Radius1,
    /// `--radius-element`.
    Radius2,
    /// `--radius-container`.
    #[default]
    Radius3,
    /// `--radius-container`, the same as [`Radius3`](Self::Radius3).
    Radius4,
    /// Fully rounded, for an avatar or a pill.
    Rounded,
}

astryx_values!(SkeletonRadius {
    None => "none",
    Radius0 => "0",
    Radius1 => "1",
    Radius2 => "2",
    Radius3 => "3",
    Radius4 => "4",
    Rounded => "rounded",
});

impl SkeletonRadius {
    /// The corner radius in `tokens`, for a container that clips to a
    /// skeleton's corners (an [`Overlay`](super::Overlay) over it).
    #[must_use]
    pub fn pixels(self, tokens: &Tokens) -> Pixels {
        let r = &tokens.radius;
        px(match self {
            Self::None => 0.0,
            Self::Radius0 => r.none,
            Self::Radius1 => r.inner,
            Self::Radius2 => r.element,
            Self::Radius3 | Self::Radius4 => r.container,
            Self::Rounded => r.full,
        })
    }
}

/// A placeholder shape for content still loading, as Astryx's `Skeleton`: a
/// block in the skeleton color at a quarter opacity that, after a second,
/// pulses up and back in ten steps over the theme's `--duration-medium-max`.
/// It holds still under reduced motion.
///
/// It fills its container by default; give it a [`width`](Self::width) and
/// [`height`](Self::height) to sketch a line of text or an avatar. Skeletons
/// with sequential [`index`](Self::index)es pulse in a wave. A skeleton is
/// decorative: the surrounding region should say it is loading.
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    width: Length,
    height: Length,
    radius: SkeletonRadius,
    index: u32,
}

impl Skeleton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            width: relative(1.0).into(),
            height: relative(1.0).into(),
            radius: SkeletonRadius::default(),
            index: 0,
        }
    }

    /// Its width: the container's by default.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Its height: the container's by default.
    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Its corner radius: [`Radius3`](SkeletonRadius::Radius3) by default.
    #[must_use]
    pub fn radius(mut self, radius: SkeletonRadius) -> Self {
        self.radius = radius;
        self
    }

    /// Its place in a run of skeletons: each index starts the pulse 100 ms
    /// later, so a run pulses in a wave.
    #[must_use]
    pub fn index(mut self, index: u32) -> Self {
        self.index = index;
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let radius = self.radius.pixels(t);
        let fill = t.color.skeleton;
        let fill = t
            .component(Component::Skeleton, &[])
            .color(Property::BackgroundColor, fill)
            .unwrap_or(fill);
        let period = t.motion.duration.medium_max;
        let start =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| cx.background_executor().now());
        let opacity = if cx.reduce_motion() || period.is_zero() {
            REST
        } else {
            window.request_animation_frame();
            let delay = DELAY + STAGGER * self.index;
            let now = cx.background_executor().now();
            pulse(
                now.saturating_duration_since(*start.read(cx)),
                delay,
                period,
            )
        };
        div()
            .w(self.width)
            .h(self.height)
            .rounded(radius)
            .bg(fill.hsla())
            .opacity(opacity)
    }
}

/// The opacity `elapsed` after the skeleton first showed: at rest through
/// `delay`, then up the steps and back down, one way per `period`.
fn pulse(elapsed: Duration, delay: Duration, period: Duration) -> f32 {
    let Some(running) = elapsed.checked_sub(delay) else {
        return REST;
    };
    let ways = running.as_secs_f64() / period.as_secs_f64();
    let way = ways.fract();
    let progress = if (ways as u64).is_multiple_of(2) {
        way
    } else {
        1.0 - way
    };
    let step = ((progress * f64::from(STEPS)) as u32).min(STEPS - 1);
    REST + STEP * step as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let skeleton = Skeleton::new("line")
            .width(px(200.0))
            .height(px(16.0))
            .radius(SkeletonRadius::Rounded)
            .index(2);
        assert_eq!(skeleton.width, px(200.0).into());
        assert_eq!(skeleton.height, px(16.0).into());
        assert_eq!(skeleton.radius, SkeletonRadius::Rounded);
        assert_eq!(skeleton.index, 2);
        let default = Skeleton::new("block");
        assert_eq!(default.width, relative(1.0).into());
        assert_eq!(default.radius, SkeletonRadius::Radius3);
    }

    #[test]
    fn the_pulse_waits_then_steps_up_and_back() {
        let ms = Duration::from_millis;
        let (delay, period) = (ms(1000), ms(400));
        assert_eq!(pulse(ms(999), delay, period), REST);
        assert_eq!(pulse(ms(1000), delay, period), REST);
        assert!((pulse(ms(1000 + 200), delay, period) - 0.625).abs() < 1e-6);
        assert!((pulse(ms(1000 + 399), delay, period) - 0.925).abs() < 1e-6);
        assert!((pulse(ms(1000 + 401), delay, period) - 0.925).abs() < 1e-6);
        assert!((pulse(ms(1000 + 700), delay, period) - 0.4).abs() < 1e-6);
    }
}
