//! Astryx's keyboard hint (`hooks/useKeyboardHint.tsx`): "← → to navigate",
//! shown below the focused item when keyboard focus first enters a group
//! that moves focus with the arrow keys.

use std::{sync::Arc, time::Duration};

use gpui::{
    AnyElement, App, ElementId, Entity, IntoElement, KeyDownEvent, ParentElement as _, Styled as _,
    Window, anchored,
    base::motion::{self, Transition},
    deferred, div, point,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    Kbd, PopoverAlignment, PopoverPlacement,
    kbd::KEY_BORDER_BOTTOM,
    popover::{Placed, place},
};
use crate::{
    AstryxStyled as _,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The hint's fade, hard-coded in Astryx's `hooks/anchoredHint.tsx`.
const FADE: Duration = Duration::from_millis(150);

/// Paints over the page and popovers, below tooltips.
const HINT_PRIORITY: usize = 150;

#[derive(Default)]
struct HintState {
    /// Focus was on one of the group's items in the last frame.
    inside: bool,
    shown: bool,
    /// Dismissed once, it does not show again for this group.
    dismissed: bool,
}

/// One group's hint for one frame.
pub(crate) struct KeyboardHint {
    state: Entity<HintState>,
    placed: Placed,
    shown: bool,
    opacity: f32,
}

impl KeyboardHint {
    /// The hint of the group keyed by `id`. `inside` is whether focus is on
    /// one of its items, `visible` whether that focus came from the keyboard.
    /// It shows when keyboard focus enters the group, and goes for good when
    /// focus leaves it or an arrow key or Escape is pressed.
    pub(crate) fn new(
        id: &ElementId,
        enabled: bool,
        inside: bool,
        visible: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let id = ElementId::NamedChild(Arc::new(id.clone()), "keyboard-hint".into());
        let state = window.use_keyed_state(id.clone(), cx, |_, _| HintState::default());
        let shown = state.update(cx, |s, _| {
            if inside && !s.inside && visible && enabled && !s.dismissed {
                s.shown = true;
            }
            if !inside && s.shown {
                s.shown = false;
                s.dismissed = true;
            }
            s.inside = inside;
            s.shown &= enabled;
            s.shown
        });
        let opacity = motion::transition(
            (id.clone(), "fade"),
            f32::from(u8::from(shown)),
            Transition::new(FADE),
            window,
            cx,
        );
        // Astryx's anchored hint (`renderAnchoredHint`): a layer below the
        // focused item's start, `--spacing-2` from it.
        let gap = cx.tokens().space.s2;
        let placed = place(
            &id,
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            gap,
            window,
            cx,
        );
        Self {
            state,
            placed,
            shown,
            opacity,
        }
    }

    /// Dismisses the hint on an arrow key or Escape: add it to the group with
    /// `capture_key_down`, which sees the key before the group moves focus.
    /// Escape then goes no further, as Astryx's layer dismissal takes it.
    pub(crate) fn on_key_down(&self) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        let state = self.state.clone();
        move |event, window, cx| {
            let key = event.keystroke.key.as_str();
            if !state.read(cx).shown || !matches!(key, "left" | "right" | "up" | "down" | "escape")
            {
                return;
            }
            state.update(cx, |s, _| {
                s.shown = false;
                s.dismissed = true;
            });
            window.refresh();
            if key == "escape" {
                cx.stop_propagation();
            }
        }
    }

    /// Notes where the focused item is, which the hint anchors to: fill the
    /// focused item (positioned `relative`) with it.
    pub(crate) fn measure(&self) -> impl IntoElement + use<> {
        self.placed.measure_trigger(self.shown)
    }

    /// The hint layer while it shows or fades out: add it to the group's
    /// positioned root, as it is placed from the item [`Self::measure`]
    /// notes.
    /// It shows the left and right arrows: the groups ported so far move
    /// along a row (Astryx's `orientation: 'horizontal'`).
    pub(crate) fn element(&self, cx: &App) -> Option<AnyElement> {
        if !self.shown && self.opacity <= 0.0 {
            return None;
        }
        let geometry = *self.placed.geometry.read(cx);
        let trigger = geometry.trigger?;
        let t = cx.tokens();
        // Until the hint has been measured, it sits as asked; it is then
        // nearly transparent, at the start of its fade.
        let origin = self.placed.boundary.map_or_else(
            || point(trigger.left(), trigger.bottom() + px(t.space.s2)),
            |bounds| bounds.origin,
        );
        let keys = ["left", "right"];
        let label = translate(cx, "@astryx.keyboardHint.toNavigate", &[]);
        // Astryx's keys and label are inline, on one baseline. A key cap
        // centers a line of the same type in its height less its bottom
        // border, so its baseline sits that much off the label's: the
        // higher of the two starts the row.
        let line = t.text.supporting.line_height();
        let cap = t.space.s5.max(line);
        let keys_below = (line + KEY_BORDER_BOTTOM - cap) / 2.0;
        let surface = div()
            .relative()
            .flex()
            .items_start()
            .py(px(t.space.s1))
            .px(px(t.space.s2))
            .rounded(px(t.radius.element))
            .bg(t.color.background_popover.hsla())
            .shadow(shadows(t.shadow.low))
            .type_style(&t.text.supporting)
            .text_color(t.color.text_secondary.hsla())
            .whitespace_nowrap()
            .when(self.opacity < 1.0, |this| this.opacity(self.opacity))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .mt(px(keys_below.max(0.0)))
                    .children(keys.map(Kbd::new)),
            )
            .child(
                div()
                    .ml(px(t.space.s1))
                    .mt(px((-keys_below).max(0.0)))
                    .child(label),
            )
            .child(self.placed.measure_layer());
        // GPUI rounds an anchored element's move from where it is laid out,
        // so it is laid out at the group's corner rather than wherever flex
        // would put it, which can be a fractional pixel.
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .child(
                    deferred(anchored().position(origin).child(surface))
                        .with_priority(HINT_PRIORITY),
                )
                .into_any_element(),
        )
    }
}
