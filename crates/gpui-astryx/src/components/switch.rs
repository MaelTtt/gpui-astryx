use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::{
    ControlSize,
    field::field_label,
    focus::{focus_handle, focus_ring, is_focus_visible},
};
use crate::{
    scope::scoped_tokens,
    theme::{ActiveTheme as _, ColorExt as _},
};

type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// An Astryx switch: an on/off control that applies immediately.
///
/// Controlled: `on_change` reports the next value; store it and pass it back
/// through [`Switch::checked`] on the next render.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    checked: bool,
    disabled: bool,
    size: ControlSize,
    on_change: Option<ChangeHandler>,
}

impl Switch {
    /// A switch; `label` is shown next to it and is its accessible name.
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

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = focus_handle(&self.id, window, cx);
        let show_focus = !self.disabled && is_focus_visible(&focus, window);
        let t = cx.tokens();
        let c = &t.color;
        // Track and thumb sizes from Astryx's `Switch.tsx` (`THUMB_SIZE` and
        // the track size styles). The thumb grows when the switch turns on and
        // keeps equal gaps to the track's end, top and bottom.
        let (width, height, thumb) = match (self.size, self.checked) {
            (ControlSize::Sm, false) => (32.0, 20.0, 14.0),
            (ControlSize::Sm, true) => (32.0, 20.0, 16.0),
            (ControlSize::Md, false) => (40.0, 24.0, 16.0),
            (ControlSize::Md, true) => (40.0, 24.0, 20.0),
        };
        let padding = (height - thumb) / 2.0;
        // Themes restyle the track (Astryx's `switch` theme target), such as
        // its `--color-background-gray`.
        let size = match self.size {
            ControlSize::Sm => "sm",
            ControlSize::Md => "md",
        };
        let mut props = vec![("size", size)];
        if self.checked {
            props.push(("checked", "checked"));
        }
        if self.disabled {
            props.push(("disabled", "disabled"));
        }
        let track_tokens = scoped_tokens(t, "switch", &props, cx).unwrap_or(t);
        let (track, hover_tint) = if self.checked {
            (track_tokens.color.accent, 0.15)
        } else {
            (track_tokens.color.background_gray, 0.05)
        };
        let track = track_tokens
            .component("switch", &props)
            .color("background-color", c.text_primary)
            .unwrap_or(track);
        let track_hover = track.mix(track_tokens.color.tint_hover, hover_tint).hsla();
        let group = SharedString::from(format!("astryx-switch-{}", self.id));
        let disabled = self.disabled;

        gpui::base::Switch::new(self.id)
            .group(group.clone())
            .checked(self.checked)
            .disabled(disabled)
            .track_focus(&focus)
            .accessibility_label(self.label.clone())
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .when_some(self.on_change, |this, on_change| {
                this.on_change(move |checked, _, window, cx| on_change(&checked, window, cx))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .when(self.checked, |this| this.justify_end())
                    .w(px(width))
                    .h(px(height))
                    .p(px(padding))
                    .rounded(px(t.radius.full))
                    .bg(track.hsla())
                    .when(disabled, |this| this.opacity(0.5))
                    .when(!disabled, |this| {
                        this.group_hover(group, move |s| s.bg(track_hover))
                    })
                    .child(
                        // Astryx rounds the thumb by 50%, not `--radius-full`,
                        // so it stays a circle when a theme squares pills.
                        div()
                            .size(px(thumb))
                            .rounded(px(thumb / 2.0))
                            .bg(c.background_surface.hsla()),
                    )
                    .when(show_focus, |this| {
                        this.child(focus_ring(t, t.focus.outline_color, t.radius.full, 0.0))
                    }),
            )
            .when(!self.label_hidden, |this| {
                this.child(field_label(self.label, disabled, cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_builder() {
        let switch = Switch::new("wifi", "Wi-Fi")
            .checked(true)
            .disabled(true)
            .size(ControlSize::Sm)
            .label_hidden(true)
            .on_change(|_, _, _| {});
        assert!(switch.checked && switch.disabled && switch.label_hidden);
        assert_eq!(switch.size, ControlSize::Sm);
        assert!(switch.on_change.is_some());
    }
}
