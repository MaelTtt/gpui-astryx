use astryx_tokens::{Component, Property};
use std::{rc::Rc, time::Duration};

use gpui::{
    Animation, AnimationExt as _, App, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, ease_in_out,
    prelude::FluentBuilder as _, px, relative,
};

use crate::{
    AstryxStyled as _,
    components::{AstryxValue as _, Tooltip, astryx_values, focus::ControlFocus, tween::tween},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The track's height, from Astryx's `ProgressBar.tsx`.
const TRACK_HEIGHT: f32 = 8.0;
/// The indeterminate fill's share of the track and its loop, from
/// `ProgressBar.tsx`.
const INDETERMINATE_WIDTH: f32 = 0.4;
const INDETERMINATE_LOOP: Duration = Duration::from_millis(1500);
/// The reduced-motion pulse: each way's duration and lowest opacity, from
/// Astryx's progress motion table (`motion/uikit/progressBar.ts`).
const PULSE: Duration = Duration::from_millis(2000);
const PULSE_FLOOR: f32 = 0.84;
/// A mark's size unless a theme sets one, from `ProgressBar.tsx`
/// (`--_progressbar-mark-width`, `--_progressbar-mark-height`).
const MARK_WIDTH: f32 = 2.0;
const MARK_HEIGHT: f32 = 8.0;

type FormatValue = Rc<dyn Fn(f32, f32) -> SharedString>;

/// The fill color of a [`ProgressBar`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProgressBarVariant {
    #[default]
    Accent,
    Success,
    Warning,
    Error,
    Neutral,
}

astryx_values!(ProgressBarVariant { Accent => "accent", Success => "success", Warning => "warning", Error => "error", Neutral => "neutral" });

/// A fixed target drawn on a [`ProgressBar`]'s track, such as a goal: a
/// tick at `value`, on the bar's own `0..max` scale.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressBarMark {
    value: f32,
    label: SharedString,
}

impl ProgressBarMark {
    /// A mark at `value` (clamped to the track), named by `label`, such as
    /// "Goal" or "Q1 target: 50%". The label is the mark's accessible name.
    pub fn new(value: f32, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
        }
    }
}

/// An Astryx progress bar: a label, an optional value label, and a track
/// filled to `value` out of `max`, or an animated fill when the amount is
/// unknown.
///
/// It fills the width of its container; set a width with [`Styled`]. A new
/// value eases the fill to it over the theme's medium duration, or lands at
/// once under reduced motion.
#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    value: f32,
    max: f32,
    value_label: bool,
    format_value: Option<FormatValue>,
    variant: ProgressBarVariant,
    indeterminate: bool,
    disabled: bool,
    marks: Vec<ProgressBarMark>,
    style: StyleRefinement,
}

impl ProgressBar {
    /// A progress bar; `label` is shown above it and names it. `id` keys the
    /// indeterminate animation.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            value: 0.0,
            max: 100.0,
            value_label: false,
            format_value: None,
            variant: ProgressBarVariant::default(),
            indeterminate: false,
            disabled: false,
            marks: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// The current value, from 0 to [`ProgressBar::max`].
    #[must_use]
    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    /// The value of a full bar; 100 by default.
    #[must_use]
    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// Show the value next to the label, as a rounded percentage unless
    /// [`ProgressBar::format_value_label`] says otherwise.
    #[must_use]
    pub fn value_label(mut self, shown: bool) -> Self {
        self.value_label = shown;
        self
    }

    /// Formats the value label from the value and the maximum.
    #[must_use]
    pub fn format_value_label(
        mut self,
        format: impl Fn(f32, f32) -> SharedString + 'static,
    ) -> Self {
        self.format_value = Some(Rc::new(format));
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: ProgressBarVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Animate the fill for progress of unknown amount; the value and value
    /// label are ignored. Under reduced motion the fill pulses in place.
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Dim the bar, for a canceled or inactive operation.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keep the label as the accessible name without drawing it.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Draw a mark on the track. Marks show whether progress is short of
    /// them or past them, take their color from what they sit on, and are
    /// each a Tab stop; an indeterminate bar draws none.
    #[must_use]
    pub fn mark(mut self, mark: ProgressBarMark) -> Self {
        self.marks.push(mark);
        self
    }

    #[must_use]
    pub fn marks(mut self, marks: impl IntoIterator<Item = ProgressBarMark>) -> Self {
        self.marks.extend(marks);
        self
    }

    /// The finite marks' shares of the track, clamped to it, with their
    /// labels. A mark at the fill's leading edge counts as on the fill,
    /// except with no progress at all.
    fn mark_shares(&self) -> Vec<(f32, bool, SharedString)> {
        if self.indeterminate {
            return Vec::new();
        }
        let max = if self.max.is_finite() { self.max } else { 0.0 };
        let (_, share) = self.share();
        self.marks
            .iter()
            .filter(|mark| mark.value.is_finite())
            .map(|mark| {
                let at = if max > 0.0 {
                    mark.value.clamp(0.0, max) / max
                } else {
                    0.0
                };
                (at, share > 0.0 && at <= share, mark.label.clone())
            })
            .collect()
    }

    /// The filled share of the track, from 0 to 1. A value or maximum that
    /// is not a finite number counts as no progress.
    fn share(&self) -> (f32, f32) {
        let max = if self.max.is_finite() { self.max } else { 0.0 };
        let value = if self.value.is_finite() {
            self.value.clamp(0.0, max.max(0.0))
        } else {
            0.0
        };
        let share = if max > 0.0 { value / max } else { 0.0 };
        (value, share)
    }
}

impl Styled for ProgressBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let variant = self.variant.astryx_name();
        // A theme can scope tokens to the whole bar (neutral's track color).
        let t = scoped_tokens(base, Component::ProgressBar, &[("variant", variant)], cx)
            .unwrap_or(base);
        let c = &t.color;
        let (value, share) = self.share();
        let show_value = self.value_label && !self.indeterminate;
        let value_text = show_value.then(|| match &self.format_value {
            Some(format) => format(value, self.max),
            None => format!("{}%", (share * 100.0).round()).into(),
        });

        let fill_variant = if self.disabled { "disabled" } else { variant };
        let fill = match self.variant {
            _ if self.disabled => c.text_secondary,
            ProgressBarVariant::Accent => c.accent,
            ProgressBarVariant::Success => c.text_success,
            ProgressBarVariant::Warning => c.text_warning,
            ProgressBarVariant::Error => c.text_error,
            ProgressBarVariant::Neutral => c.text_secondary,
        };
        let fill = t
            .component(Component::ProgressBarFill, &[("variant", fill_variant)])
            .color(Property::BackgroundColor, fill)
            .unwrap_or(fill);
        let track = t
            .component(Component::ProgressBarTrack, &[])
            .color(Property::BackgroundColor, c.background_muted)
            .unwrap_or(c.background_muted);
        let (label_color, value_color) = if self.disabled {
            (c.text_disabled, c.text_disabled)
        } else {
            (c.text_primary, c.text_secondary)
        };
        let reduce_motion = cx.reduce_motion();
        // Astryx moves the fill with a transform transition. A bar that turns
        // indeterminate and back starts again from its value.
        let fill_id = ElementId::Name(format!("{}-fill", self.id).into());
        let drawn = if self.indeterminate {
            share
        } else {
            tween(
                fill_id,
                share,
                t.motion.duration.medium,
                t.motion.ease.standard,
                !reduce_motion,
                window,
                cx,
            )
        };
        let marks: Vec<_> = self
            .mark_shares()
            .into_iter()
            .enumerate()
            .map(|(i, (at, on_fill, label))| {
                let placement = if on_fill { "fill" } else { "track" };
                let color = match self.variant {
                    _ if !on_fill && self.disabled => c.text_secondary,
                    _ if !on_fill => c.text_primary,
                    ProgressBarVariant::Accent if !self.disabled => c.on_accent,
                    _ => c.background_surface,
                };
                let color = t
                    .component(
                        Component::ProgressBarMark,
                        &[("variant", fill_variant), ("placement", placement)],
                    )
                    .color(Property::BackgroundColor, color)
                    .unwrap_or(color);
                let id = ElementId::Name(format!("{}-mark-{i}", self.id).into());
                let tooltip_id = ElementId::Name(format!("{id}-tooltip").into());
                let focus = ControlFocus::new(&id, false, window, cx);
                // A zero-width column at the mark's share of the track; the
                // tick is centered on it, overhanging it equally both ways.
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(relative(at))
                    .w(px(0.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    // The label shows above the mark on hover and focus
                    // (`ProgressBarMarkTooltip.tsx`).
                    .child(
                        Tooltip::new(tooltip_id, label.clone()).flex_none().trigger(
                            div()
                                .id(id)
                                .track_focus(&focus.handle.clone().tab_stop(true))
                                .role(Role::Image)
                                .aria_label(label)
                                .relative()
                                .flex_none()
                                .w(px(MARK_WIDTH))
                                .h(px(MARK_HEIGHT))
                                .bg(color.hsla())
                                .children(focus.ring(t, t.focus.outline_color, 0.0, 0.0)),
                        ),
                    )
            })
            .collect();
        let body = cx.theme().body_font();
        let style = self.style;

        let fill_bar = div().h_full().rounded(px(t.radius.full)).bg(fill.hsla());
        let fill_bar = if self.indeterminate {
            if reduce_motion {
                fill_bar
                    .w_full()
                    .with_animation(
                        self.id.clone(),
                        Animation::new(PULSE).repeat().with_easing(|delta| {
                            // There and back: one pass each way.
                            let there = if delta < 0.5 {
                                delta * 2.0
                            } else {
                                2.0 - delta * 2.0
                            };
                            ease_in_out(there)
                        }),
                        |this, delta| this.opacity(1.0 - (1.0 - PULSE_FLOOR) * delta),
                    )
                    .into_any_element()
            } else {
                // Slides from one fill width before the track to one and a
                // half after it, as Astryx's `translateX(-100%)` to
                // `translateX(250%)`.
                fill_bar
                    .absolute()
                    .top_0()
                    .w(relative(INDETERMINATE_WIDTH))
                    .with_animation(
                        self.id.clone(),
                        Animation::new(INDETERMINATE_LOOP)
                            .repeat()
                            .with_easing(ease_in_out),
                        |this, delta| {
                            this.left(relative(INDETERMINATE_WIDTH * (3.5 * delta - 1.0)))
                        },
                    )
                    .into_any_element()
            }
        } else {
            fill_bar.w(relative(drawn)).into_any_element()
        };

        scope(
            (!core::ptr::eq(t, base)).then_some(t),
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(48.0))
                .gap(px(t.space.s1))
                .font_stack(body)
                .when(!self.label_hidden || show_value, |this| {
                    this.child(
                        div()
                            .flex()
                            .justify_between()
                            .items_baseline()
                            .type_style(&t.text.body)
                            .when(!self.label_hidden, |this| {
                                this.child(
                                    div()
                                        .font_weight(FontWeight(t.font.weight.medium))
                                        .text_color(label_color.hsla())
                                        .child(self.label),
                                )
                            })
                            .when_some(value_text, |this, text| {
                                this.child(
                                    div()
                                        // GPUI rounds a text element's width
                                        // up; aligning the text inside a box
                                        // that grows keeps it on the edge.
                                        .when(!self.label_hidden, |this| this.flex_1().text_right())
                                        .font_weight(FontWeight(t.font.weight.normal))
                                        .text_color(value_color.hsla())
                                        .child(text),
                                )
                            }),
                    )
                })
                .child(
                    // Marks share the track's box but not its clip, so a
                    // themed tall mark can overhang it.
                    div()
                        .relative()
                        .w_full()
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(TRACK_HEIGHT))
                                .rounded(px(t.radius.full))
                                .overflow_hidden()
                                .bg(track.hsla())
                                // Astryx dims the track and fill together;
                                // GPUI fades each, so the fill also shows a
                                // quarter of the track through it, a step
                                // too small to see on these tones. Marks
                                // keep full opacity, for their focus ring.
                                .when(self.disabled, |this| this.opacity(0.5))
                                .when(self.indeterminate || drawn > 0.0, |this| {
                                    this.child(fill_bar)
                                }),
                        )
                        .children(marks),
                )
                .map(|mut this| {
                    this.style().refine(&style);
                    this
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_bar_builder() {
        let bar = ProgressBar::new("upload", "Upload")
            .value(3.0)
            .max(4.0)
            .value_label(true)
            .format_value_label(|v, m| format!("{v} of {m}").into())
            .variant(ProgressBarVariant::Success)
            .indeterminate(true)
            .disabled(true)
            .label_hidden(true)
            .mark(ProgressBarMark::new(2.0, "Goal"))
            .marks([ProgressBarMark::new(4.0, "Stretch")]);
        assert_eq!(bar.share(), (3.0, 0.75));
        assert_eq!(bar.marks.len(), 2);
        // An indeterminate bar draws no marks.
        assert!(bar.mark_shares().is_empty());
        assert!(bar.value_label && bar.indeterminate && bar.disabled && bar.label_hidden);
        assert_eq!(bar.variant, ProgressBarVariant::Success);
        assert_eq!(
            bar.format_value.as_ref().map(|f| f(3.0, 4.0)),
            Some("3 of 4".into())
        );
    }

    #[test]
    fn progress_bar_clamps_its_share() {
        let share = |value, max| ProgressBar::new("p", "P").value(value).max(max).share().1;
        assert_eq!(share(150.0, 100.0), 1.0);
        assert_eq!(share(-5.0, 100.0), 0.0);
        assert_eq!(share(5.0, 0.0), 0.0);
        assert_eq!(share(f32::NAN, 100.0), 0.0);
        assert_eq!(share(5.0, f32::INFINITY), 0.0);
    }

    #[test]
    fn marks_are_placed_and_know_what_they_sit_on() {
        let shares = |value| {
            ProgressBar::new("p", "P")
                .value(value)
                .marks([
                    ProgressBarMark::new(25.0, "Low"),
                    ProgressBarMark::new(50.0, "Edge"),
                    ProgressBarMark::new(150.0, "Past"),
                    ProgressBarMark::new(f32::NAN, "Dropped"),
                ])
                .mark_shares()
                .into_iter()
                .map(|(at, on_fill, _)| (at, on_fill))
                .collect::<Vec<_>>()
        };
        assert_eq!(shares(50.0), [(0.25, true), (0.5, true), (1.0, false)]);
        // With no progress there is no fill to sit on.
        assert!(
            !ProgressBar::new("p", "P")
                .mark(ProgressBarMark::new(0.0, "Start"))
                .mark_shares()[0]
                .1
        );
    }
}
