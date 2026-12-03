use std::{cell::Cell, rc::Rc};

use astryx_tokens::Component;
use gpui::{
    Anchor, AnyElement, App, ElementId, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, Styled as _, Window,
    base::LayoutDirection, canvas, div, prelude::FluentBuilder as _, px, relative,
};

use super::{
    Button, ButtonVariant, drop_shadows,
    focus::{ControlFocus, is_focus_visible},
    padding_box,
    tooltip::entrance,
};
use crate::{
    components::astryx_values,
    fade,
    i18n::translate,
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
pub(crate) fn anchor(placement: PopoverPlacement, alignment: PopoverAlignment) -> Anchor {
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

/// The direction of a layer's entrance step, toward its trigger on each
/// axis, mirrored in right-to-left layouts.
pub(crate) fn toward(placement: PopoverPlacement, cx: &App) -> (f32, f32) {
    let rtl = LayoutDirection::global(cx).is_rtl();
    match placement {
        PopoverPlacement::Below => (0.0, -1.0),
        PopoverPlacement::Above => (0.0, 1.0),
        PopoverPlacement::End if !rtl => (-1.0, 0.0),
        PopoverPlacement::Start if rtl => (-1.0, 0.0),
        PopoverPlacement::End | PopoverPlacement::Start => (1.0, 0.0),
    }
}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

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
/// (`gpui-base`'s `Popover`). After the content, Tab reaches a close
/// button that shows below the surface only while it has focus, for
/// keyboard and screen reader users.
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
    close_button: bool,
    close_button_label: Option<SharedString>,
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
            close_button: true,
            close_button_label: None,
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
    /// popover is at least as wide as the trigger. Either way it keeps the
    /// spacing scale's step 4 from each window edge.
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

    /// Whether Tab past the content reaches the close button that shows
    /// only while focused (on by default).
    #[must_use]
    pub fn has_close_button(mut self, close_button: bool) -> Self {
        self.close_button = close_button;
        self
    }

    /// The close button's label, already translated; Astryx's
    /// `@astryx.popover.close`, "Close popover", by default (see
    /// [`crate::i18n`]).
    #[must_use]
    pub fn close_button_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_button_label = Some(label.into());
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The trigger's width from the last frame. The popup shows its
        // content from the frame after it measures the trigger, so the
        // width is known by then.
        let trigger_width =
            window.use_keyed_state((self.id.clone(), "trigger-width"), cx, |_, _| px(0.0));
        let measure = trigger_width.clone();
        let min_width = *trigger_width.read(cx);
        let trigger = self.trigger;
        let content = self.content;
        let (width, padding) = (self.width, self.padding);
        let close_label = self.close_button.then(|| {
            self.close_button_label
                .unwrap_or_else(|| translate(cx, "@astryx.popover.close", &[]))
        });
        let close_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "close".into());
        // Whether the popover was open in the last frame: the entrance plays
        // again on each open, so it resets while the popover is closed.
        let was_open = window
            .use_keyed_state((self.id.clone(), "open"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let entrance_id = self.id.clone();
        let gap = cx.tokens().space.s1;
        if !was_open.get() {
            entrance(entrance_id.clone(), false, gap, window, cx);
        }
        let toward = toward(self.placement, cx);
        gpui::base::Popover::new(self.id)
            .anchor(anchor(self.placement, self.alignment))
            .offset(px(cx.tokens().space.s1))
            .overlay_closable(self.light_dismiss)
            .when_some(self.open, gpui::base::Popover::open)
            .when_some(self.on_open_change, |popover, handler| {
                popover.on_open_change(move |open, window, cx| handler(open, window, cx))
            })
            .trigger_with(move |open, _, _| {
                was_open.set(open);
                div()
                    .relative()
                    .flex()
                    .child(trigger)
                    .child(
                        canvas(
                            move |bounds, _, cx| {
                                measure.update(cx, |width, _| *width = bounds.size.width);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .into_any_element()
            })
            .content(move |state, window, cx| {
                let close = close_label.clone().map(|label| {
                    let popover = cx.entity();
                    let wrapper = window
                        .use_keyed_state(close_id.clone(), cx, |_, cx| cx.focus_handle())
                        .read(cx)
                        .clone();
                    let shown = wrapper.contains_focused(window, cx);
                    // Astryx's visually hidden wrapper, which shows the
                    // button centered under the surface once it holds focus.
                    // Clipped to nothing rather than made invisible, which
                    // would take the button out of the Tab order.
                    div()
                        .track_focus(&wrapper)
                        .absolute()
                        .left_0()
                        .map(|this| {
                            if shown {
                                this.right_0().top(relative(1.0)).flex().justify_center()
                            } else {
                                this.top_0().size_0().overflow_hidden()
                            }
                        })
                        .child(
                            Button::new((close_id.clone(), "button"), label)
                                .variant(ButtonVariant::Secondary)
                                .on_click(move |_, window, cx| {
                                    popover.update(cx, |state, cx| state.dismiss(window, cx));
                                    window.refresh();
                                }),
                        )
                });
                let entering = entrance(entrance_id, true, gap, window, cx);
                let t = cx.tokens();
                let radius = t.radius.container;
                let handle = state.focus_handle(cx);
                let focus = ControlFocus {
                    visible: is_focus_visible(&handle, window),
                    handle,
                };
                // Astryx keeps a layer `--spacing-4` from the viewport edges.
                let room = window.viewport_size().width - px(2.0 * t.space.s4);
                let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
                    .into_iter()
                    .partition(|shadow| shadow.inset);
                let surface = div()
                    .relative()
                    .left(px(toward.0 * entering.step))
                    .top(px(toward.1 * entering.step))
                    .when(entering.opacity < 1.0, |this| {
                        this.opacity(entering.opacity)
                    })
                    .flex()
                    .flex_col()
                    .p(px(padding.unwrap_or(t.space.s3)))
                    .rounded(px(radius))
                    .bg(t.color.background_popover.hsla())
                    .max_w(room)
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
                    .children(content.map(|content| {
                        fade::publish_backdrop(t.color.background_popover, content, cx)
                    }))
                    .children(focus.ring(t, t.focus.outline_color, radius, 0.0))
                    .children(close);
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
            .light_dismiss(false)
            .has_close_button(false)
            .close_button_label("Close");
        assert!(popover.content.is_some());
        assert_eq!(popover.placement, PopoverPlacement::Above);
        assert_eq!(popover.alignment, PopoverAlignment::End);
        assert_eq!(popover.open, Some(true));
        assert!(popover.on_open_change.is_some());
        assert_eq!(popover.width, Some(px(240.0)));
        assert_eq!(popover.padding, Some(8.0));
        assert!(!popover.light_dismiss && !popover.close_button);
        assert_eq!(popover.close_button_label.as_deref(), Some("Close"));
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
