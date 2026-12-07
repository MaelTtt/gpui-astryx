use astryx_tokens::{Component, Property};
use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::{
    AstryxValue as _, ControlSize,
    field::field_label,
    focus::{ControlFocus, hover_group},
    indicator::{faded_mark, half},
    toggle_setters,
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
}

toggle_setters!(Switch);

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = ControlFocus::new(&self.id, self.disabled, window, cx);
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
        let mut props = vec![("size", self.size.astryx_name())];
        if self.checked {
            props.push(("checked", "checked"));
        }
        if self.disabled {
            props.push(("disabled", "disabled"));
        }
        let track_tokens = scoped_tokens(t, Component::Switch, &props, cx).unwrap_or(t);
        let (track, hover_tint) = if self.checked {
            (track_tokens.color.accent, 0.15)
        } else {
            (track_tokens.color.background_gray, 0.05)
        };
        let track = track_tokens
            .component(Component::Switch, &props)
            .color(Property::BackgroundColor, c.text_primary)
            .unwrap_or(track);
        let track_hover = track.mix(track_tokens.color.tint_hover, hover_tint);
        // Pressed with a mouse, the overlay covers the track and the thumb
        // alike (Switch.tsx's `pressedImage` on both).
        let track_pressed = c.overlay_pressed.over(track_hover).hsla();
        let thumb_pressed = c.overlay_pressed.over(c.background_surface).hsla();
        let track_hover = track_hover.hsla();
        let group = hover_group("switch", &self.id);
        let disabled = self.disabled;
        let thumb_color = if disabled {
            faded_mark(c.background_surface, track, cx)
        } else {
            c.background_surface.hsla()
        };

        gpui::base::Switch::new(self.id)
            .group(group.clone())
            .checked(self.checked)
            .disabled(disabled)
            .track_focus(&focus.handle)
            .accessibility_label(self.label.clone())
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .when_some(self.on_change, |this, on_change| {
                this.on_change(move |checked, _, window, cx| on_change(&checked, window, cx))
            })
            .child(
                div()
                    .id("track")
                    .flex()
                    .flex_none()
                    .items_center()
                    .when(self.checked, |this| this.justify_end())
                    .w(px(width))
                    .h(px(height))
                    .p(px(padding))
                    .rounded(px(t.radius.full))
                    .when(disabled, |this| this.bg(half(track)))
                    .when(!disabled, |this| {
                        this.bg(track.hsla())
                            .group_hover(group.clone(), move |s| s.bg(track_hover))
                            .group_active(group.clone(), move |s| s.bg(track_pressed))
                    })
                    .child(
                        // Astryx rounds the thumb by 50%, not `--radius-full`,
                        // so it stays a circle when a theme squares pills.
                        div()
                            .id("thumb")
                            .size(px(thumb))
                            .rounded(px(thumb / 2.0))
                            .bg(thumb_color)
                            .when(!disabled, |this| {
                                // A hitbox, which `group_active` needs (see
                                // `indicator::with_press_overlay`).
                                this.group_hover(group.clone(), |s| s)
                                    .group_active(group, move |s| s.bg(thumb_pressed))
                            }),
                    )
                    .children(focus.ring(t, t.focus.outline_color, t.radius.full, 0.0)),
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
