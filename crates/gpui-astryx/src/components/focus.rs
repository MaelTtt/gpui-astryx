//! Astryx's keyboard focus outline.
//!
//! GPUI box shadows paint a filled shape, which shows through transparent
//! controls, and a border changes layout. So the outline is its own element:
//! absolutely positioned around the control, outside layout, drawn only while
//! the control has keyboard-visible focus, like CSS `:focus-visible`.

use astryx_tokens::{Color, Tokens};
use gpui::{
    App, Div, ElementId, FocusHandle, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::theme::ColorExt as _;

/// The focus handle a control keeps across frames, keyed by its id. Passed to
/// `gpui-base` through `track_focus`, so the control can read its own state.
pub(crate) fn focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

/// Whether GPUI would apply `focus_visible` styles to the control.
pub(crate) fn is_focus_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// An outline `focus.outline_offset` outside a box with corner `radius` and a
/// border of `border` pixels. Add it as the last child of the box.
pub(crate) fn focus_ring(t: &Tokens, color: Color, radius: f32, border: f32) -> Div {
    let outset = border + t.focus.outline_offset + t.focus.outline_width;
    div()
        .absolute()
        .top(px(-outset))
        .left(px(-outset))
        .right(px(-outset))
        .bottom(px(-outset))
        .when(radius > 0.0, |this| {
            this.rounded(px(radius + t.focus.outline_offset + t.focus.outline_width))
        })
        .border(px(t.focus.outline_width))
        .border_color(color.hsla())
}
