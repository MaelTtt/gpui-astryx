use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, Window,
    base::CheckboxState, div, prelude::FluentBuilder as _, px,
};

use super::{
    ControlSize,
    focus::{focus_handle, focus_ring, is_focus_visible},
};
use crate::{
    AstryxStyled as _,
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
        let theme = cx.theme();
        let t = theme.tokens();
        let c = &t.color;
        let side = match self.size {
            ControlSize::Sm => 16.0,
            ControlSize::Md => 18.0,
        };
        let checked = self.checked;
        let border_width = t.size.border_width.max(1.5);
        let (fill, border) = if checked {
            (c.accent, c.accent)
        } else {
            (c.background_surface, c.border_emphasized)
        };

        gpui::base::Checkbox::new(self.id)
            .checked(checked)
            .disabled(self.disabled)
            .track_focus(&focus)
            .accessibility_label(self.label.clone())
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .font_stack(theme.body_font())
            .type_style(&t.text.body)
            .text_color(c.text_primary.hsla())
            .when(self.disabled, |this| this.opacity(0.5))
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
                    .border_color(border.hsla())
                    .bg(fill.hsla())
                    .text_color(c.on_accent.hsla())
                    .text_size(px(side - 4.0))
                    .line_height(px(side))
                    .when(checked, |this| this.child("✓"))
                    .when(show_focus, |this| {
                        this.child(focus_ring(
                            t,
                            t.focus.outline_color,
                            t.radius.inner,
                            border_width,
                        ))
                    }),
            )
            .when(!self.label_hidden, |this| this.child(self.label))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_builder() {
        let checkbox = Checkbox::new("terms", "Accept")
            .checked(true)
            .disabled(true)
            .size(ControlSize::Sm)
            .label_hidden(true)
            .on_change(|_, _, _| {});
        assert!(checkbox.checked && checkbox.disabled && checkbox.label_hidden);
        assert_eq!(checkbox.size, ControlSize::Sm);
        assert!(checkbox.on_change.is_some());
    }
}
