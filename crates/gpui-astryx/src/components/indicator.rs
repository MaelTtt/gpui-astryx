//! What Astryx's checkbox and radio indicators share: their colors in each
//! state, how a disabled one fades, and the layer a press paints.

use astryx_tokens::{Color, ColorTokens};
use gpui::{
    App, Div, Hsla, InteractiveElement as _, ParentElement as _, Rgba, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use crate::{
    container,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// `color` at half its alpha: what `opacity: 0.5` on a box makes of the
/// one layer it paints.
pub(crate) fn half(color: Color) -> Hsla {
    let mut color = color.hsla();
    color.a *= 0.5;
    color
}

/// The opaque color a mark (a switch's thumb, a radio's dot, a checkmark)
/// shows on a disabled control. Astryx fades the whole control with
/// `opacity: 0.5`, which composites the mark over its fill first and fades
/// the result over what lies under the control. GPUI has no group opacity
/// and would fade the mark over the faded fill instead, so the fill sits at
/// [`half`] its alpha beside the mark, and the mark paints opaque in the
/// color the browser composites over the surface under the control (the
/// page, a `Card` or a `Popover`).
pub(crate) fn faded_mark(mark: Color, fill: Color, cx: &App) -> Hsla {
    let under = container::surface(cx).map_or(cx.tokens().color.background_body, color_of);
    mark.over(fill.over(under)).mix(under, 0.5).hsla()
}

fn color_of(color: Hsla) -> Color {
    let Rgba { r, g, b, a } = color.into();
    let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    Color {
        r: byte(r),
        g: byte(g),
        b: byte(b),
        a: byte(a),
    }
}

/// An indicator's fill and border, and both under the pointer, from
/// `CheckboxIndicator.tsx` and `RadioIndicator.tsx`: the accent when filled
/// (checked, or mixed), the surface with an emphasized border otherwise.
pub(crate) struct IndicatorColors {
    fill: Color,
    border: Color,
    fill_hover: Color,
    border_hover: Color,
}

impl IndicatorColors {
    /// The fill under the mark.
    pub(crate) fn fill(&self) -> Color {
        self.fill
    }

    pub(crate) fn new(filled: bool, disabled: bool, c: &ColorTokens) -> Self {
        let (fill, border, fill_hover, border_hover) = if filled {
            let hover = c.accent.mix(c.tint_hover, 0.15);
            (c.accent, c.accent, hover, hover)
        } else {
            (
                c.background_surface,
                c.border_emphasized,
                c.background_surface.mix(c.tint_hover, 0.05),
                c.border_emphasized.mix(c.tint_hover, 0.2),
            )
        };
        let (fill, border) = match (disabled, filled) {
            (true, true) => (fill, c.border),
            (true, false) => (c.background_muted, c.border),
            (false, _) => (fill, border),
        };
        Self {
            fill,
            border,
            fill_hover,
            border_hover,
        }
    }

    /// Paints the fill and border on `this`, a box with a `border_width`
    /// border and `radius` corners, hovered with `group`.
    ///
    /// A disabled indicator fades to half. Astryx fades the whole box with
    /// `opacity: 0.5`, but GPUI fades each quad on its own, which would let
    /// the fill show through the faded border. Painting the fill inside the
    /// border, and the border already blended over the fill, gives what the
    /// browser composites. Each sits at [`half`] its alpha rather than under
    /// an `opacity`, which would fade the mark inside too (see
    /// [`faded_mark`]).
    pub(crate) fn paint(
        &self,
        this: Div,
        disabled: bool,
        radius: f32,
        border_width: f32,
        group: SharedString,
    ) -> Div {
        let Self {
            fill,
            border,
            fill_hover,
            border_hover,
        } = *self;
        if disabled {
            this.border_color(half(border.over(fill))).child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .rounded(px((radius - border_width).max(0.0)))
                    .bg(half(fill)),
            )
        } else {
            this.border_color(border.hsla())
                .bg(fill.hsla())
                .group_hover(group, move |s| {
                    s.bg(fill_hover.hsla()).border_color(border_hover.hsla())
                })
        }
    }
}

/// Astryx's press layer over an indicator (`indicatorPressOverlay` with
/// `indicatorPressPaintStyles.activeFill`): the pressed overlay over the
/// whole box, border included, while `group` is pressed. Like Astryx's
/// `::after` on the indicator's slot, it is a sibling after the box, so it
/// paints over the box's border.
pub(crate) fn with_press_overlay(
    indicator: Div,
    disabled: bool,
    group: SharedString,
    tint: Color,
    radius: f32,
) -> Div {
    div()
        .relative()
        .flex()
        .flex_none()
        .child(indicator)
        .when(!disabled, |this| {
            this.child(
                div()
                    .id("astryx-press")
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .rounded(px(radius))
                    // GPUI reads `group_active` only on an element with a
                    // hitbox, and inserts one for `group_hover` but not for
                    // `group_active` alone.
                    .group_hover(group.clone(), |s| s)
                    .group_active(group, move |s| s.bg(tint.hsla())),
            )
        })
}
