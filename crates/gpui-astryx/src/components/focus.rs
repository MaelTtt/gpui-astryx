//! Astryx's keyboard focus outline.
//!
//! GPUI box shadows paint a filled shape, which shows through transparent
//! controls, and a border changes layout. So the outline is its own element:
//! absolutely positioned around the control, outside layout, drawn only while
//! the control has keyboard-visible focus, like CSS `:focus-visible`.

use std::cell::RefCell;

use astryx_tokens::{Color, Tokens};
use gpui::{
    App, Bounds, Div, ElementId, FocusHandle, IntoElement, Pixels, SharedString, Styled as _,
    WeakFocusHandle, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::theme::ColorExt as _;

/// A focusable control's focus for one render: the handle it keeps across
/// frames, keyed by its id, and whether it shows its outline.
pub(crate) struct ControlFocus {
    /// Passed to `gpui-base` through `track_focus`, so the control can read
    /// its own state.
    pub(crate) handle: FocusHandle,
    /// Keyboard-visible focus on an enabled control.
    pub(crate) visible: bool,
}

impl ControlFocus {
    pub(crate) fn new(id: &ElementId, disabled: bool, window: &mut Window, cx: &mut App) -> Self {
        let handle = window
            .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let visible = !disabled && is_focus_visible(&handle, window);
        Self { handle, visible }
    }

    /// The [`focus_ring`] while the outline shows: add it with `children` as
    /// the box's last child.
    pub(crate) fn ring(&self, t: &Tokens, color: Color, radius: f32, border: f32) -> Option<Div> {
        self.visible.then(|| focus_ring(t, color, radius, border))
    }

    /// While the control has focus, a box that notes where the control is,
    /// so a dialog it opens can enter from its side (`bounds_of`). Add it
    /// with `children`.
    pub(crate) fn locator(&self, window: &Window) -> Option<impl IntoElement + use<>> {
        self.handle.is_focused(window).then(|| {
            // Weak: a kept handle outlives its control, and GPUI moves focus
            // on from a handle that is still alive.
            let handle = self.handle.downgrade();
            canvas(
                move |bounds, _, _| {
                    FOCUSED_BOUNDS.with(|noted| *noted.borrow_mut() = Some((handle, bounds)));
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0()
        })
    }

    /// An outline drawn just inside the box instead, as CSS
    /// `outline-offset: calc(-1 * --focus-outline-width)` draws it, for a
    /// box with corner `radius` that sits flush against others (a menu row).
    pub(crate) fn inset_ring(&self, t: &Tokens, color: Color, radius: f32) -> Option<Div> {
        self.visible.then(|| {
            div()
                .absolute()
                .inset_0()
                .when(radius > 0.0, |this| this.rounded(px(radius)))
                .border(px(t.focus.outline_width))
                .border_color(color.hsla())
        })
    }
}

thread_local! {
    /// The focused control and where it was last drawn. Not a GPUI global:
    /// updating one notifies its observers, which a paint must not do.
    static FOCUSED_BOUNDS: RefCell<Option<(WeakFocusHandle, Bounds<Pixels>)>> =
        const { RefCell::new(None) };
}

/// Where the control `handle` focuses was last drawn, while it had focus.
pub(crate) fn bounds_of(handle: &FocusHandle) -> Option<Bounds<Pixels>> {
    FOCUSED_BOUNDS.with(|noted| {
        noted
            .borrow()
            .as_ref()
            .filter(|(focused, _)| focused.upgrade().as_ref() == Some(handle))
            .map(|(_, bounds)| *bounds)
    })
}

/// The hover group a control's parts style themselves by, unique to the
/// control: `kind` names the component, such as `"switch"`.
pub(crate) fn hover_group(kind: &str, id: &ElementId) -> SharedString {
    format!("astryx-{kind}-{id}").into()
}

/// Whether GPUI would apply `focus_visible` styles to the control.
pub(crate) fn is_focus_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// An outline `focus.outline_offset` outside a box with corner `radius` and a
/// border of `border` pixels. Add it as the last child of the box.
fn focus_ring(t: &Tokens, color: Color, radius: f32, border: f32) -> Div {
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
