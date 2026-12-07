use std::rc::Rc;

use gpui::{
    App, Div, ElementId, Hsla, InteractiveElement as _, IntoElement, LineCap, LineJoin,
    ParentElement as _, PathBuilder, PathStyle, RenderOnce, SharedString, StrokeOptions,
    Styled as _, Window, base::CheckboxState, canvas, div, point, prelude::FluentBuilder as _, px,
};

use super::{
    ControlSize,
    field::field_label,
    focus::{ControlFocus, hover_group},
    indicator::{IndicatorColors, with_press_overlay},
    toggle_setters,
};
use crate::{
    fade::Fade,
    theme::{ActiveTheme as _, ColorExt as _},
};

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

    /// Show the mixed state (a dash), as for a parent of partly selected
    /// items. It wins over [`Checkbox::checked`]; activating it reports
    /// `true`.
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }
}

toggle_setters!(Checkbox);

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = ControlFocus::new(&self.id, self.disabled, window, cx);
        let t = cx.tokens();
        let state = if self.indeterminate {
            CheckboxState::Indeterminate
        } else if self.checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let disabled = self.disabled;
        let group = hover_group("checkbox", &self.id);

        gpui::base::Checkbox::new(self.id)
            .group(group.clone())
            .state(state)
            .disabled(disabled)
            .track_focus(&focus.handle)
            .accessibility_label(self.label.clone())
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .when_some(self.on_change, |this, on_change| {
                this.on_change(move |state, _, window, cx| {
                    on_change(&(state == CheckboxState::Checked), window, cx);
                })
            })
            .child(indicator(
                self.size,
                state,
                disabled,
                disabled.then(|| Fade::new(0.5, cx)),
                Some(&focus),
                group,
                cx,
            ))
            .when(!self.label_hidden, |this| {
                this.child(field_label(self.label, disabled, cx))
            })
    }
}

/// Astryx's `CheckboxIndicator`: the box, its check or dash, the ring while
/// `focus` shows one, and the press layer while `group` is pressed. `fade`
/// is the opacity of the control it sits in, if that is faded.
pub(crate) fn indicator(
    size: ControlSize,
    state: CheckboxState,
    disabled: bool,
    fade: Option<Fade>,
    focus: Option<&ControlFocus>,
    group: SharedString,
    cx: &App,
) -> Div {
    let t = cx.tokens();
    let c = &t.color;
    // Box and mark sizes from Astryx's `CheckboxIndicator.tsx`.
    let (side, check) = match size {
        ControlSize::Sm => (20.0, 12.0),
        ControlSize::Md => (24.0, 14.0),
    };
    let filled = state != CheckboxState::Unchecked;
    let colors = IndicatorColors::new(filled, disabled, c);
    let mark = fade
        .map_or(c.on_accent, |fade| fade.color(c.on_accent))
        .hsla();
    let border_width = t.size.border_width;
    with_press_overlay(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded(px(t.radius.inner))
            .border(px(border_width))
            .map(|this| colors.paint(this, fade, t.radius.inner, border_width, group.clone()))
            .map(|this| match state {
                CheckboxState::Checked => this.child(checkmark(check, mark)),
                CheckboxState::Indeterminate => this.child(
                    div()
                        .w(px(side / 2.0))
                        .h(px(2.0))
                        .rounded(px(t.radius.full))
                        .bg(mark),
                ),
                CheckboxState::Unchecked => this,
            })
            .children(focus.and_then(|focus| {
                focus.ring(t, t.focus.outline_color, t.radius.inner, border_width)
            })),
        disabled,
        group,
        c.overlay_pressed,
        t.radius.inner,
    )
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
