//! A number that eases to each new value it is given, as a CSS transition
//! eases a property: the value a component last drew is kept across frames,
//! keyed by an element id.

use std::time::{Duration, Instant};

use astryx_tokens::CubicBezier;
use gpui::{App, ElementId, Window};

#[derive(Default)]
struct Tween {
    /// The value it is easing to, once it has drawn.
    target: Option<f32>,
    /// Where the running transition started.
    from: f32,
    started: Option<Instant>,
}

impl Tween {
    fn progress(&self, now: Instant, duration: Duration) -> Option<f32> {
        let started = self.started?;
        let duration = duration.as_secs_f32();
        Some(if duration > 0.0 {
            ((now - started).as_secs_f32() / duration).min(1.0)
        } else {
            1.0
        })
    }

    fn current(&self, now: Instant, duration: Duration, ease: CubicBezier) -> Option<f32> {
        let target = self.target?;
        Some(match self.progress(now, duration) {
            Some(p) => self.from + (target - self.from) * ease.ease(p),
            None => target,
        })
    }
}

/// The value to draw this frame for a component whose value is `target`:
/// on a change it eases from what was drawn last, over `duration` on
/// `ease`, asking for frames until it lands. The first value, and every
/// value while `animate` is false (reduced motion), lands at once. A change
/// mid-transition starts from where the transition is, as CSS does.
pub(crate) fn tween(
    id: ElementId,
    target: f32,
    duration: Duration,
    ease: CubicBezier,
    animate: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    // The executor's clock, which tests can advance.
    let now = cx.background_executor().now();
    let state = window.use_keyed_state(id, cx, |_, _| Tween::default());
    let (value, running) = state.update(cx, |tween, _| {
        if tween.target != Some(target) {
            let drawn = tween.current(now, duration, ease);
            tween.started = drawn.filter(|_| animate).map(|_| now);
            tween.from = drawn.unwrap_or(target);
            tween.target = Some(target);
        }
        if !animate || tween.progress(now, duration).is_some_and(|p| p >= 1.0) {
            tween.started = None;
        }
        (
            tween.current(now, duration, ease).unwrap_or(target),
            tween.started.is_some(),
        )
    });
    if running {
        window.request_animation_frame();
    }
    value
}
