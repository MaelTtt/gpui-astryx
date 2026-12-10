//! Wheel events that stop at the innermost container they scroll.

use std::{cell::Cell, rc::Rc};

use gpui::{
    App, DispatchPhase, ElementId, InteractiveElement, ParentElement, Pixels, Point, ScrollEvent,
    ScrollHandle, Styled as _, Window, canvas, point, px,
};

/// GPUI hands a wheel event to every scroll container under the pointer,
/// so a page scrolls along with a scrollable area or tab strip inside it.
/// A browser scrolls only the innermost container that can still move that
/// way, and passes the wheel on to the next one out once it reaches its end.
pub(crate) trait ContainScroll: InteractiveElement + ParentElement + Sized {
    /// Stops a wheel event that moved this container, which tracks `handle`,
    /// from reaching the containers around it.
    fn contain_scroll(self, handle: &ScrollHandle) -> Self {
        let before = Rc::new(Cell::new(handle.offset()));
        let watched = (handle.clone(), before.clone());
        // GPUI's own listener moves the offset before this element's
        // `on_scroll` runs, so the offset is noted in the capture phase.
        let watcher = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let (handle, before) = watched;
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        before.set(handle.offset());
                    }
                });
            },
        )
        .absolute()
        .size_0();
        let handle = handle.clone();
        self.child(watcher).on_scroll(move |_, _, cx| {
            let max = handle.max_offset();
            // GPUI clamps the offset at the next layout.
            let shown =
                |at: Point<Pixels>| point(at.x.clamp(-max.x, px(0.0)), at.y.clamp(-max.y, px(0.0)));
            if shown(before.get()) != shown(handle.offset()) {
                cx.stop_propagation();
            }
        })
    }
}

impl<E: InteractiveElement + ParentElement> ContainScroll for E {}

/// The scroll handle a container with `id` keeps across frames.
pub(crate) fn scroll_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> ScrollHandle {
    let key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "contained-scroll".into());
    window
        .use_keyed_state(key, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone()
}
