//! Wheel events that stop at the innermost container they scroll, and
//! mouse-wheel steps that glide instead of jumping.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, DispatchPhase, ElementId, Entity, EntityId, InteractiveElement, ParentElement, Pixels,
    Point, ScrollEvent, ScrollHandle, Styled as _, Window, canvas, point, px,
};

/// How long a mouse-wheel step glides, about as long as a browser takes.
const GLIDE: Duration = Duration::from_millis(150);

/// A container's glide toward where the mouse wheel sent it.
#[derive(Default)]
struct Glide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    started: Option<Instant>,
    /// The offset the glide last set: anything else moving the container
    /// (a key, a touchpad, `set_offset`) ends the glide.
    shown: Point<Pixels>,
    /// Counts glides, so a step that starts a new one ends the frames of
    /// the one before.
    generation: u64,
}

/// What a container's listeners share within a frame.
struct Watch {
    handle: ScrollHandle,
    /// The offset before GPUI's own listener moved it.
    before: Cell<Point<Pixels>>,
    /// The glide state kept across frames and the view to redraw.
    glide: RefCell<Option<(Entity<Glide>, EntityId)>>,
}

/// GPUI hands a wheel event to every scroll container under the pointer,
/// so a page scrolls along with a scrollable area or tab strip inside it.
/// A browser scrolls only the innermost container that can still move that
/// way, and passes the wheel on to the next one out once it reaches its end.
/// A browser also eases a mouse wheel's steps (GPUI's lines) over a few
/// frames, where GPUI jumps by three lines at once; a touchpad's pixels
/// follow the fingers as they are.
pub trait ContainScroll: InteractiveElement + ParentElement + Sized {
    /// Scrolls like a browser: stops a wheel event that moved this
    /// container, which tracks `handle`, from reaching the containers around
    /// it, and glides over a mouse wheel's steps (at once under reduced
    /// motion).
    fn contain_scroll(self, handle: &ScrollHandle) -> Self {
        let watch = Rc::new(Watch {
            handle: handle.clone(),
            before: Cell::new(handle.offset()),
            glide: RefCell::new(None),
        });
        let watched = watch.clone();
        // GPUI's own listener moves the offset before this element's
        // `on_scroll` runs, so the offset is noted in the capture phase.
        let watcher = canvas(
            |_, _, _| {},
            move |_, (), window, cx| {
                let glide = window.use_keyed_state("wheel-glide", cx, |_, _| Glide::default());
                *watched.glide.borrow_mut() = Some((glide, window.current_view()));
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        watched.before.set(watched.handle.offset());
                    }
                });
            },
        )
        .absolute()
        .size_0();
        self.child(watcher)
            .on_scroll(move |event: &ScrollEvent, window, cx| {
                let handle = &watch.handle;
                let max = handle.max_offset();
                // GPUI clamps the offset at the next layout.
                let shown = |at: Point<Pixels>| {
                    point(at.x.clamp(-max.x, px(0.0)), at.y.clamp(-max.y, px(0.0)))
                };
                let (before, after) = (watch.before.get(), handle.offset());
                if shown(before) == shown(after) {
                    return;
                }
                cx.stop_propagation();
                let Some((glide, view)) = watch.glide.borrow().clone() else {
                    return;
                };
                if event.delta.precise() || cx.reduce_motion() {
                    glide.update(cx, |glide, _| glide.started = None);
                    return;
                }
                let now = cx.background_executor().now();
                let generation = glide.update(cx, |glide, _| {
                    // A step during a glide adds to where that one was going.
                    let base = if glide.started.is_some() && glide.shown == before {
                        glide.to
                    } else {
                        before
                    };
                    let to = shown(base + (after - before));
                    *glide = Glide {
                        from: before,
                        to,
                        started: Some(now),
                        shown: before,
                        generation: glide.generation + 1,
                    };
                    glide.generation
                });
                handle.set_offset(before);
                glide_frame(glide, handle.clone(), view, generation, window);
            })
    }
}

impl<E: InteractiveElement + ParentElement> ContainScroll for E {}

/// Moves a glide on by a frame, until it lands or another one replaces it.
fn glide_frame(
    glide: Entity<Glide>,
    handle: ScrollHandle,
    view: EntityId,
    generation: u64,
    window: &mut Window,
) {
    window.on_next_frame(move |window, cx| {
        let now = cx.background_executor().now();
        let next = glide.update(cx, |glide, _| {
            let started = glide.started?;
            if glide.generation != generation {
                return None;
            }
            if handle.offset() != glide.shown {
                glide.started = None;
                return None;
            }
            let progress = (now.saturating_duration_since(started).as_secs_f32()
                / GLIDE.as_secs_f32())
            .min(1.0);
            // Ease out (cubic): fast at the step, settling into place.
            let eased = 1.0 - (1.0 - progress).powi(3);
            let at = glide.from + (glide.to - glide.from) * eased;
            glide.shown = at;
            if progress >= 1.0 {
                glide.started = None;
            }
            Some((at, progress < 1.0))
        });
        let Some((at, more)) = next else {
            return;
        };
        handle.set_offset(at);
        cx.notify(view);
        if more {
            glide_frame(glide, handle, view, generation, window);
        }
    });
}

/// The scroll handle a container with `id` keeps across frames.
pub(crate) fn scroll_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> ScrollHandle {
    let key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "contained-scroll".into());
    window
        .use_keyed_state(key, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone()
}
