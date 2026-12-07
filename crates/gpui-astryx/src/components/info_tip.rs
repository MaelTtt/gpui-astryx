//! Astryx's `InfoTip`: a small "i" button that reveals help in a tooltip
//! (`InfoTip/InfoTip.tsx`). Fields put one after their label
//! (`labelTooltip`).

use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Window, prelude::FluentBuilder as _, px,
};

use super::{
    Tooltip,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
};
use crate::theme::{ActiveTheme as _, ColorExt as _};

/// Astryx's default `size`, `sm`: a 16-pixel icon.
const ICON_SIZE: f32 = 16.0;

/// An info button: hover and keyboard focus preview its help, a press
/// (click, Enter or Space) pins it open until Escape, a second press, a
/// press outside or focus leaving.
#[derive(IntoElement)]
pub(crate) struct InfoTip {
    id: ElementId,
    content: SharedString,
    label: SharedString,
}

#[derive(Default)]
struct PinState {
    pinned: bool,
    /// The button had focus while pinned, so losing it ends the pin.
    had_focus: bool,
    /// How many times the pin ended, which closes the preview too.
    closes: u64,
}

impl PinState {
    fn unpin(&mut self) {
        if self.pinned {
            self.pinned = false;
            self.had_focus = false;
            self.closes += 1;
        }
    }
}

impl InfoTip {
    /// `label` is the button's accessible name.
    pub(crate) fn new(
        id: impl Into<ElementId>,
        content: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            content: content.into(),
            label: label.into(),
        }
    }
}

impl RenderOnce for InfoTip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| PinState::default());
        let button_id = ElementId::Name(format!("{}-button", self.id).into());
        let focus = ControlFocus::new(&button_id, false, window, cx);
        let focused = focus.handle.is_focused(window);
        let (pinned, closes) = state.update(cx, |s, _| {
            if s.pinned && focused {
                s.had_focus = true;
            } else if s.pinned && s.had_focus {
                s.unpin();
            }
            (s.pinned, s.closes)
        });
        let t = cx.tokens();
        let padding = t.space.s0_5;
        let radius = ICON_SIZE / 2.0 + padding;
        let hover = t.color.icon_primary.hsla();
        let icon = Glyph::Info.of(&cx.theme().astryx().icons);
        let (click, escape, outside) = (state.clone(), state.clone(), state);

        let button = gpui::base::Button::new(button_id)
            .relative()
            .flex_none()
            .p(px(padding))
            .rounded(px(t.radius.full))
            .text_color(t.color.icon_secondary.hsla())
            .hover(move |s| s.text_color(hover))
            .cursor_pointer()
            .track_focus(&focus.handle)
            .accessibility_label(self.label)
            .on_click(move |_, window, cx| {
                click.update(cx, |s, _| {
                    if s.pinned {
                        s.unpin();
                    } else {
                        s.pinned = true;
                    }
                });
                window.refresh();
            })
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" && escape.read(cx).pinned {
                    escape.update(cx, |s, _| s.unpin());
                    window.refresh();
                }
            })
            .on_mouse_down_out(move |_, window, cx| {
                if outside.read(cx).pinned {
                    outside.update(cx, |s, _| s.unpin());
                    window.refresh();
                }
            })
            .child(current_color_icon(icon, ICON_SIZE, 0.0))
            .children(focus.ring(t, t.focus.outline_color, radius, 0.0));

        Tooltip::new(
            ElementId::Name(format!("{}-tooltip", self.id).into()),
            self.content,
        )
        .flex_none()
        .dismissals(closes)
        .when(pinned, |this| this.open(true))
        .trigger(button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_tip_builder() {
        let tip = InfoTip::new("help", "Shown to editors only", "About Name");
        assert_eq!(tip.content.as_ref(), "Shown to editors only");
        assert_eq!(tip.label.as_ref(), "About Name");
    }

    #[test]
    fn a_pin_ends_once() {
        let mut state = PinState {
            pinned: true,
            had_focus: true,
            closes: 0,
        };
        state.unpin();
        state.unpin();
        assert!(!state.pinned && !state.had_focus);
        assert_eq!(state.closes, 1);
    }
}
