use std::{rc::Rc, time::Instant};

use astryx_tokens::Component;
use gpui::{
    Anchor, AnyElement, App, Bounds, ElementId, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Point, RenderOnce, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, div, point, prelude::FluentBuilder as _, px, size,
};

use super::{
    drop_shadows,
    focus::{ControlFocus, is_focus_visible},
    padding_box,
};
use crate::{
    components::astryx_values,
    container,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// Which side of its trigger a [`Popover`] opens on. `Start` and `End` are
/// the inline sides, mirrored in right-to-left layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PopoverPlacement {
    Above,
    #[default]
    Below,
    Start,
    End,
}

/// Where a [`Popover`] lines up along its trigger's side.
///
/// Above or below the trigger, `Start` lines up the starting edges, `Center`
/// the centers and `End` the ending edges. Beside the trigger (`Start` and
/// `End` placements) the popover is always centered on it: GPUI Kit's popup
/// anchors have no corner beside a trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PopoverAlignment {
    #[default]
    Start,
    Center,
    End,
}

astryx_values!(PopoverPlacement { Above => "above", Below => "below", Start => "start", End => "end" });
astryx_values!(PopoverAlignment { Start => "start", Center => "center", End => "end" });

/// The popup corner GPUI Kit places at the trigger: the corner of the
/// popover that touches the trigger's side, written left to right (the popup
/// mirrors it for right-to-left layouts).
fn anchor(placement: PopoverPlacement, alignment: PopoverAlignment) -> Anchor {
    use PopoverAlignment as A;
    use PopoverPlacement as P;
    match (placement, alignment) {
        (P::Below, A::Start) => Anchor::TopLeft,
        (P::Below, A::Center) => Anchor::TopCenter,
        (P::Below, A::End) => Anchor::TopRight,
        (P::Above, A::Start) => Anchor::BottomLeft,
        (P::Above, A::Center) => Anchor::BottomCenter,
        (P::Above, A::End) => Anchor::BottomRight,
        (P::End, _) => Anchor::LeftCenter,
        (P::Start, _) => Anchor::RightCenter,
    }
}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// An open popover's entrance, kept while its content renders.
struct Entrance {
    started: Instant,
    /// Where the surface starts, from its resting place: a step toward the
    /// trigger, once the surface has been laid out beside it.
    step: Option<Point<Pixels>>,
}

/// The step toward `trigger` a surface laid out at `surface` slides in
/// from, as Astryx's `layerEntranceSide`: on the axis along which the two
/// centers are furthest apart in half their joint size (the vertical one on
/// a tie), no further than `step` nor than the room between them, so it
/// never starts over the trigger. A surface over the trigger's center takes
/// no step.
fn entrance_step(surface: Bounds<Pixels>, trigger: Bounds<Pixels>, step: Pixels) -> Point<Pixels> {
    let none = point(px(0.0), px(0.0));
    let (s, t) = (surface.center(), trigger.center());
    let covers = t.x > surface.left()
        && t.x < surface.right()
        && t.y > surface.top()
        && t.y < surface.bottom();
    if covers || surface.size.width <= px(0.0) || surface.size.height <= px(0.0) {
        return none;
    }
    let apart_x = (s.x - t.x) / ((surface.size.width + trigger.size.width) / 2.0);
    let apart_y = (s.y - t.y) / ((surface.size.height + trigger.size.height) / 2.0);
    if apart_y.abs() >= apart_x.abs() {
        let below = apart_y > 0.0;
        let gap = if below {
            surface.top() - trigger.bottom()
        } else {
            trigger.top() - surface.bottom()
        };
        let reach = step.min(gap.max(px(0.0)));
        point(px(0.0), if below { -reach } else { reach })
    } else {
        let right = apart_x > 0.0;
        let gap = if right {
            surface.left() - trigger.right()
        } else {
            trigger.left() - surface.right()
        };
        let reach = step.min(gap.max(px(0.0)));
        point(if right { -reach } else { reach }, px(0.0))
    }
}

/// Content that opens over the page next to its trigger, as Astryx's
/// `Popover`: a raised surface (the popover background, the container
/// radius, the low shadow), at least as wide as the trigger unless given a
/// width.
///
/// Clicking the trigger, or Enter or Space on it, asks to toggle the
/// popover; Escape and a click outside ask to close it. With
/// [`open`](Self::open) the popover is controlled: it shows what `open`
/// says, and [`on_open_change`](Self::on_open_change) reports each request.
/// Opening moves focus into the content and closing gives it back
/// (`gpui-base`'s `Popover`).
///
/// The surface is no taller or wider than the window less the spacing
/// scale's step 4 on each side; longer content scrolls inside it.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    trigger: AnyElement,
    content: Option<AnyElement>,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    open: Option<bool>,
    on_open_change: Option<OpenChange>,
    width: Option<Pixels>,
    padding: Option<f32>,
    light_dismiss: bool,
}

impl Popover {
    pub fn new(id: impl Into<ElementId>, trigger: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            trigger: trigger.into_any_element(),
            content: None,
            placement: PopoverPlacement::default(),
            alignment: PopoverAlignment::default(),
            open: None,
            on_open_change: None,
            width: None,
            padding: None,
            light_dismiss: true,
        }
    }

    #[must_use]
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    #[must_use]
    pub fn alignment(mut self, alignment: PopoverAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Shows the popover while `open`, whatever the user does; report
    /// their requests with [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with the open state the user asks for, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// A fixed width, which may be narrower than the trigger. Without it the
    /// popover is at least as wide as the trigger. Either way it is no wider
    /// than the window less the spacing scale's step 4 on each side.
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Padding inside the surface, in pixels. Defaults to the spacing scale's
    /// step 3.
    #[must_use]
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Whether a click outside asks to close the popover (on by default).
    #[must_use]
    pub fn light_dismiss(mut self, light_dismiss: bool) -> Self {
        self.light_dismiss = light_dismiss;
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The trigger's bounds from the last frame. The popup shows its
        // content from the frame after it measures the trigger, so they are
        // known by then.
        let trigger_bounds =
            window.use_keyed_state((self.id.clone(), "trigger-bounds"), cx, |_, _| {
                Bounds::<Pixels>::default()
            });
        let measure = trigger_bounds.clone();
        let trigger_at = *trigger_bounds.read(cx);
        let min_width = trigger_at.size.width;
        let entrance_id = ElementId::Name(format!("{}-entrance", self.id).into());
        let trigger = self.trigger;
        let content = self.content;
        let (width, padding) = (self.width, self.padding);
        let scroll_id = ElementId::Name(format!("{}-scroll", self.id).into());
        // Astryx keeps a layer `--spacing-4` from the viewport edges.
        let gutter = px(cx.tokens().space.s4);
        let viewport = window.viewport_size();
        let boundary = Bounds::new(
            point(gutter, gutter),
            size(
                (viewport.width - gutter * 2.0).max(px(0.0)),
                (viewport.height - gutter * 2.0).max(px(0.0)),
            ),
        );
        gpui::base::Popover::new(self.id)
            .anchor(anchor(self.placement, self.alignment))
            .offset(px(cx.tokens().space.s1))
            .boundary(boundary)
            .overlay_closable(self.light_dismiss)
            .when_some(self.open, gpui::base::Popover::open)
            .when_some(self.on_open_change, |popover, handler| {
                popover.on_open_change(move |open, window, cx| handler(open, window, cx))
            })
            .trigger_with(move |_, _, _| {
                div()
                    .relative()
                    .flex()
                    .child(trigger)
                    .child(
                        canvas(
                            move |bounds, _, cx| {
                                measure.update(cx, |at, _| *at = bounds);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .into_any_element()
            })
            .content(move |state, window, cx| {
                // Astryx's layer entrance on a fine pointer: the surface
                // fades in and slides a step in from its trigger's side over
                // `--duration-fast-max` on `--ease-standard`, and appears at
                // once under reduced motion. Its scale from 0.95 is left out:
                // GPUI cannot scale an element. The state lives while the
                // content renders, so each opening plays it again.
                let now = cx.background_executor().now();
                let entrance = window.use_keyed_state(entrance_id.clone(), cx, |_, _| Entrance {
                    started: now,
                    step: None,
                });
                let (shown, step) = {
                    let t = cx.tokens();
                    let duration = t.motion.duration.fast_max.as_secs_f32();
                    let e = entrance.read(cx);
                    let p = if cx.reduce_motion() || duration <= 0.0 {
                        1.0
                    } else {
                        ((now - e.started).as_secs_f32() / duration).min(1.0)
                    };
                    (t.motion.ease.standard.ease(p), e.step)
                };
                if shown < 1.0 {
                    window.request_animation_frame();
                }
                // Until the surface has been laid out it is transparent, so
                // where it starts does not show.
                let offset = step.map_or(point(px(0.0), px(0.0)), |s| s * (1.0 - shown));
                let reach = px(cx.tokens().space.s2);
                let measure_surface = canvas(
                    move |bounds, _, cx| {
                        entrance.update(cx, |e, _| {
                            if e.step.is_none() && trigger_at.size.width > px(0.0) {
                                e.step = Some(entrance_step(bounds, trigger_at, reach));
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full();
                let t = cx.tokens();
                let radius = t.radius.container;
                let handle = state.focus_handle(cx);
                let focus = ControlFocus {
                    visible: is_focus_visible(&handle, window),
                    handle,
                };
                // Astryx keeps a layer `--spacing-4` from the viewport edges.
                let viewport = window.viewport_size();
                let room = viewport.width - px(2.0 * t.space.s4);
                let headroom = (viewport.height - px(2.0 * t.space.s4)).max(px(0.0));
                let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
                    .into_iter()
                    .partition(|shadow| shadow.inset);
                let surface = div()
                    .relative()
                    .left(offset.x)
                    .top(offset.y)
                    .when(shown < 1.0, |this| this.opacity(shown))
                    .flex()
                    .flex_col()
                    .rounded(px(radius))
                    .bg(t.color.background_popover.hsla())
                    .max_w(room)
                    .max_h(headroom)
                    .map(|this| match width {
                        Some(width) => this.w(width.min(room)),
                        None => this.min_w(min_width.min(room)),
                    })
                    .when(!outset.is_empty(), |this| {
                        this.child(drop_shadows(outset, [radius; 4], 0.0))
                    })
                    // Before the content, so the shadow paints under it.
                    .when(!inset.is_empty(), |this| {
                        this.child(padding_box(0.0, [radius; 4]).shadow(inset))
                    })
                    // The scroll area sits inside the surface so the drop
                    // shadow and the focus ring outside it are not clipped.
                    .child(
                        div()
                            .id(scroll_id.clone())
                            .flex()
                            .flex_col()
                            .min_h_0()
                            .overflow_scroll()
                            .p(px(padding.unwrap_or(t.space.s3)))
                            .children(content.map(|content| {
                                let surface = t.color.background_popover.hsla();
                                container::publish_surface(surface, content)
                            })),
                    )
                    .children(focus.ring(t, t.focus.outline_color, radius, 0.0))
                    .when(step.is_none(), |this| this.child(measure_surface));
                // Themes recolor text inside the surface (`astryx-popover`).
                scope(scoped_tokens(t, Component::Popover, &[], cx), surface)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popover_builder() {
        let popover = Popover::new("details", "Open")
            .content("Details")
            .placement(PopoverPlacement::Above)
            .alignment(PopoverAlignment::End)
            .open(true)
            .on_open_change(|_, _, _| {})
            .width(px(240.0))
            .padding(8.0)
            .light_dismiss(false);
        assert!(popover.content.is_some());
        assert_eq!(popover.placement, PopoverPlacement::Above);
        assert_eq!(popover.alignment, PopoverAlignment::End);
        assert_eq!(popover.open, Some(true));
        assert!(popover.on_open_change.is_some());
        assert_eq!(popover.width, Some(px(240.0)));
        assert_eq!(popover.padding, Some(8.0));
        assert!(!popover.light_dismiss);
    }

    #[test]
    fn entrance_steps_toward_the_trigger_no_further_than_the_gap() {
        let at =
            |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
        let trigger = at(100.0, 100.0, 80.0, 32.0);
        let step = px(8.0);
        let cases = [
            // Below with a 4px gap: up, by the gap.
            (at(100.0, 136.0, 200.0, 60.0), point(px(0.0), px(-4.0))),
            // Above with room to spare: down, by the step.
            (at(100.0, 20.0, 200.0, 60.0), point(px(0.0), px(8.0))),
            // Beside it, at the end and at the start.
            (at(184.0, 80.0, 120.0, 60.0), point(px(-4.0), px(0.0))),
            (at(-30.0, 80.0, 120.0, 60.0), point(px(8.0), px(0.0))),
            // Overlapping it: no room, no step.
            (at(120.0, 120.0, 200.0, 60.0), point(px(0.0), px(0.0))),
        ];
        for (surface, expected) in cases {
            assert_eq!(
                entrance_step(surface, trigger, step),
                expected,
                "{surface:?}"
            );
        }
    }

    #[test]
    fn placement_and_alignment_pick_the_popup_corner() {
        use PopoverAlignment as A;
        use PopoverPlacement as P;
        let cases = [
            (P::Below, A::Start, Anchor::TopLeft),
            (P::Below, A::Center, Anchor::TopCenter),
            (P::Below, A::End, Anchor::TopRight),
            (P::Above, A::Start, Anchor::BottomLeft),
            (P::Above, A::Center, Anchor::BottomCenter),
            (P::Above, A::End, Anchor::BottomRight),
            (P::End, A::Center, Anchor::LeftCenter),
            (P::End, A::Start, Anchor::LeftCenter),
            (P::Start, A::Center, Anchor::RightCenter),
            (P::Start, A::End, Anchor::RightCenter),
        ];
        for (placement, alignment, expected) in cases {
            assert_eq!(
                anchor(placement, alignment),
                expected,
                "{placement:?} {alignment:?}"
            );
        }
    }
}
