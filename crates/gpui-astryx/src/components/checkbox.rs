use std::rc::Rc;

use gpui::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, LineCap, LineJoin,
    ParentElement as _, PathBuilder, PathStyle, RenderOnce, SharedString, StrokeOptions,
    Styled as _, Window, base::CheckboxState, canvas, div, point, prelude::FluentBuilder as _, px,
};

use super::{
    ControlSize,
    field::field_label,
    focus::{focus_handle, focus_ring, is_focus_visible},
};
use crate::theme::{ActiveTheme as _, ColorExt as _};

type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// An Astryx checkbox with its label.
///
/// Controlled: `on_change` reports the next value; store it and pass it back
/// through [`Checkbox::checked`] on the next render.
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    checked: bool,
    indeterminate: bool,
    disabled: bool,
    size: ControlSize,
    on_change: Option<ChangeHandler>,
}

impl Checkbox {
    /// A checkbox; `label` is shown next to it and is its accessible name.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            checked: false,
            indeterminate: false,
            disabled: false,
            size: ControlSize::default(),
            on_change: None,
        }
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Show the mixed state (a dash), as for a parent of partly selected
    /// items. It wins over [`Checkbox::checked`]; activating it reports
    /// `true`.
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Keep the label as the accessible name without drawing it.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Called with the next value, by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus_handle(&self.id, window, cx);
        let show_focus = !self.disabled && is_focus_visible(&focus, window);
        let t = cx.tokens();
        let c = &t.color;
        // Box and mark sizes from Astryx's `CheckboxIndicator.tsx`.
        let (side, check) = match self.size {
            ControlSize::Sm => (20.0, 12.0),
            ControlSize::Md => (24.0, 14.0),
        };
        let state = if self.indeterminate {
            CheckboxState::Indeterminate
        } else if self.checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let filled = state != CheckboxState::Unchecked;
        let disabled = self.disabled;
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
        let border_width = t.size.border_width;
        let group = SharedString::from(format!("astryx-checkbox-{}", self.id));

        gpui::base::Checkbox::new(self.id)
            .group(group.clone())
            .state(state)
            .disabled(disabled)
            .track_focus(&focus)
            .accessibility_label(self.label.clone())
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .when_some(self.on_change, |this, on_change| {
                this.on_change(move |state, _, window, cx| {
                    on_change(&(state == CheckboxState::Checked), window, cx);
                })
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(side))
                    .rounded(px(t.radius.inner))
                    .border(px(border_width))
                    .map(|this| {
                        if disabled {
                            // Astryx fades the whole box with `opacity: 0.5`,
                            // but GPUI fades each quad on its own, which
                            // would let the fill show through the faded
                            // border. Painting the fill inside the border,
                            // and the border already blended over the fill,
                            // gives what the browser composites.
                            this.border_color(border.over(fill).hsla())
                                .opacity(0.5)
                                .child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .left_0()
                                        .right_0()
                                        .bottom_0()
                                        .rounded(px((t.radius.inner - border_width).max(0.0)))
                                        .bg(fill.hsla()),
                                )
                        } else {
                            this.border_color(border.hsla())
                                .bg(fill.hsla())
                                .group_hover(group, move |s| {
                                    s.bg(fill_hover.hsla()).border_color(border_hover.hsla())
                                })
                        }
                    })
                    .map(|this| match state {
                        CheckboxState::Checked => this.child(checkmark(check, c.on_accent.hsla())),
                        CheckboxState::Indeterminate => this.child(
                            div()
                                .w(px(side / 2.0))
                                .h(px(2.0))
                                .rounded(px(t.radius.full))
                                .bg(c.on_accent.hsla()),
                        ),
                        CheckboxState::Unchecked => this,
                    })
                    .when(show_focus, |this| {
                        this.child(focus_ring(
                            t,
                            t.focus.outline_color,
                            t.radius.inner,
                            border_width,
                        ))
                    }),
            )
            .when(!self.label_hidden, |this| {
                this.child(field_label(self.label, disabled, cx))
            })
    }
}

/// Astryx's check: `M8.5 2.5L4 7.5L1.5 5` stroked 1.5 wide with round caps
/// and joins on a 10 × 10 view box, drawn `side` pixels square.
fn checkmark(side: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let scale = side / 10.0;
            let at = |x: f32, y: f32| {
                point(
                    bounds.origin.x + px(x * scale),
                    bounds.origin.y + px(y * scale),
                )
            };
            let mut path =
                PathBuilder::stroke(px(1.5 * scale)).with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: 1.5 * scale,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..StrokeOptions::default()
                }));
            path.move_to(at(8.5, 2.5));
            path.line_to(at(4.0, 7.5));
            path.line_to(at(1.5, 5.0));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_builder() {
        let checkbox = Checkbox::new("terms", "Accept")
            .checked(true)
            .indeterminate(true)
            .disabled(true)
            .size(ControlSize::Sm)
            .label_hidden(true)
            .on_change(|_, _, _| {});
        assert!(checkbox.checked && checkbox.indeterminate);
        assert!(checkbox.disabled && checkbox.label_hidden);
        assert_eq!(checkbox.size, ControlSize::Sm);
        assert!(checkbox.on_change.is_some());
    }
}
