//! Astryx's `Tooltip`: short text over the page next to its trigger, on
//! hover and on keyboard focus (`Tooltip/Tooltip.tsx`, `useTooltip.tsx`).
//!
//! Timing, the one tooltip a window shows and its placement come from
//! `gpui-base`'s `TooltipOverlay`, which [`init`] mounts in every window root.

use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, AnyView, App, AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle,
    FontWeight, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels,
    Refineable as _, Render, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, WeakEntity, Window,
    base::{
        LayoutDirection, Placement, Root, RootPlugin, TooltipDefaults, TooltipOverlay,
        TooltipRequest, TooltipTransition,
    },
    canvas, div,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    astryx_values,
    focus::{ControlFocus, is_focus_visible},
};
use crate::{
    AstryxStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// Which side of its trigger a [`Tooltip`] opens on. `Start` and `End` are
/// the inline sides, mirrored in right-to-left layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TooltipPlacement {
    #[default]
    Above,
    Below,
    Start,
    End,
}

astryx_values!(TooltipPlacement { Above => "above", Below => "below", Start => "start", End => "end" });

impl TooltipPlacement {
    fn side(self, cx: &App) -> Placement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        match self {
            Self::Above => Placement::Top,
            Self::Below => Placement::Bottom,
            Self::Start if rtl => Placement::Right,
            Self::Start => Placement::Left,
            Self::End if rtl => Placement::Left,
            Self::End => Placement::Right,
        }
    }
}

/// Astryx's default `delay`.
const SHOW_DELAY: Duration = Duration::from_millis(200);
/// How long a tooltip stays after the pointer leaves, so it can cross to
/// the next trigger: Astryx's `HOVER_BRIDGE_DELAY` (`useTooltip.tsx`).
const HIDE_GRACE: Duration = Duration::from_millis(100);
/// `maxWidth: 300` on the tooltip content (`useTooltip.tsx`).
const MAX_WIDTH: f32 = 300.0;

/// Sets Astryx's tooltip timing and mounts the tooltip layer in every window
/// root opened from now on.
pub(crate) fn init(cx: &mut App) {
    TooltipDefaults::new()
        .with_show_delay(SHOW_DELAY)
        .with_grace_period(HIDE_GRACE)
        .install(cx);
    Root::register_plugin::<TooltipLayer>(cx, TooltipLayer::new);
}

/// A window's tooltip layer: `gpui-base`'s overlay, drawing Astryx's
/// surface, and which trigger it shows a tooltip for.
pub(crate) struct TooltipLayer {
    overlay: Entity<TooltipOverlay>,
    owner: Option<ElementId>,
}

impl TooltipLayer {
    fn new(_: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        Self {
            overlay: cx.new(|_| TooltipOverlay::new().render_with(surface)),
            owner: None,
        }
    }

    /// The layer of the window's root, if it has one.
    fn of(window: &Window, cx: &App) -> Option<Entity<Self>> {
        window
            .root::<Root>()
            .flatten()
            .and_then(|root| root.read(cx).plugin::<Self>())
    }

    fn show(
        &mut self,
        owner: ElementId,
        request: TooltipRequest,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.owner = Some(owner);
        self.overlay
            .update(cx, |overlay, cx| overlay.request_show(request, window, cx));
    }

    /// Hides `owner`'s tooltip, after the grace period unless `now`. Another
    /// trigger's tooltip stays.
    fn hide(
        &mut self,
        owner: &ElementId,
        now: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.owner.as_ref() != Some(owner) {
            return;
        }
        self.owner = None;
        self.overlay.update(cx, |overlay, cx| {
            if now {
                overlay.hide(cx);
            } else {
                overlay.request_hide(window, cx);
            }
        });
    }
}

impl Render for TooltipLayer {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.overlay.clone()
    }
}

impl RootPlugin for TooltipLayer {}

/// Astryx's tooltip surface: the inverted surface Toast paints too, body
/// text, at most 300 pixels wide.
fn surface(view: AnyView, _: TooltipTransition, _: &mut Window, cx: &mut App) -> AnyElement {
    let t = cx.tokens();
    gpui::base::Tooltip::new("astryx-tooltip")
        .max_w(px(MAX_WIDTH))
        .py(px(t.space.s1))
        .px(px(t.space.s2))
        .rounded(px(t.radius.container))
        .bg(t.color.background_inverted.hsla())
        .text_color(t.color.background_surface.hsla())
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.body)
        .font_weight(FontWeight(t.font.weight.normal))
        .child(view)
        .into_any_element()
}

/// What the overlay draws for one trigger: its text while the trigger is on
/// screen. A trigger that went away takes its tooltip with it.
struct TooltipContent {
    text: SharedString,
    trigger: WeakEntity<TriggerState>,
    layer: WeakEntity<TooltipLayer>,
    owner: ElementId,
}

impl Render for TooltipContent {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if self.trigger.upgrade().is_none() {
            let (layer, owner) = (self.layer.clone(), self.owner.clone());
            cx.defer_in(window, move |_, window, cx| {
                let _ = layer.update(cx, |layer, cx| layer.hide(&owner, true, window, cx));
            });
        }
        self.text.clone()
    }
}

/// A trigger's state across frames.
struct TriggerState {
    focus: FocusHandle,
    bounds: Bounds<Pixels>,
    hovered: bool,
    /// Escape or a press closed the tooltip; it stays closed until the
    /// pointer and focus leave.
    dismissed: bool,
    /// What the user asks for: hover or keyboard focus, unless dismissed.
    wanted: bool,
    /// Whether the overlay was asked to show this trigger's tooltip.
    shown: bool,
    /// The owner's last [`Tooltip::dismissals`] count.
    dismissals: u64,
    /// The last frame's [`Tooltip::open`]: a tooltip waiting out its
    /// delay shows at once when it becomes controlled open.
    open: Option<bool>,
}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

enum Trigger {
    Element(AnyElement),
    Text(SharedString),
}

/// Short text that explains its trigger, as Astryx's `Tooltip`: an inverted
/// surface above the trigger (or on another side), shown after the pointer
/// rests on the trigger for 200 ms or while keyboard focus is in it, and
/// hidden when both leave or on Escape.
///
/// [`trigger`](Self::trigger) wraps any element; [`text`](Self::text) makes
/// the text itself the trigger, a tab stop with an underline that hints at
/// the tooltip. With [`open`](Self::open) the tooltip is controlled, and
/// [`on_open_change`](Self::on_open_change) reports what the user asks for.
///
/// The tooltip shows in windows opened with [`crate::open_window`] (or any
/// `gpui-base` root opened after [`crate::init`]); elsewhere the trigger
/// draws alone.
#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    content: SharedString,
    trigger: Option<Trigger>,
    placement: TooltipPlacement,
    delay: Duration,
    enabled: bool,
    open: Option<bool>,
    on_open_change: Option<OpenChange>,
    hover_indication: Option<bool>,
    dismissals: Option<u64>,
    style: StyleRefinement,
}

/// Styles the box around the trigger, a flex row that hugs it: give it the
/// trigger's own sizing (`flex_1`, `w_full`) when the trigger has one.
impl Styled for Tooltip {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Tooltip {
    pub fn new(id: impl Into<ElementId>, content: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            content: content.into(),
            trigger: None,
            placement: TooltipPlacement::default(),
            delay: SHOW_DELAY,
            enabled: true,
            open: None,
            on_open_change: None,
            hover_indication: None,
            dismissals: None,
            style: StyleRefinement::default(),
        }
    }

    /// The element the tooltip explains. Focus anywhere inside it shows the
    /// tooltip when it comes from the keyboard.
    #[must_use]
    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(Trigger::Element(trigger.into_any_element()));
        self
    }

    /// Text the tooltip explains, which becomes a tab stop and is underlined
    /// to hint at the tooltip.
    #[must_use]
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.trigger = Some(Trigger::Text(text.into()));
        self
    }

    #[must_use]
    pub fn placement(mut self, placement: TooltipPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// How long the pointer rests on the trigger before the tooltip shows
    /// (200 ms by default). Moving from one tooltip's trigger to the next
    /// shows the next one at once.
    #[must_use]
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Whether hover and focus show the tooltip (on by default).
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Shows the tooltip while `open`, whatever the user does; report their
    /// requests with [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with the open state the user asks for (hover or keyboard focus
    /// arriving or leaving, Escape), by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Whether the trigger is underlined to hint at the tooltip. By default
    /// only a [`text`](Self::text) trigger is.
    #[must_use]
    pub fn hover_indication(mut self, indication: bool) -> Self {
        self.hover_indication = Some(indication);
        self
    }

    /// How many times the trigger's owner closed the tooltip: a new count
    /// closes it as Escape does, until the pointer and focus leave.
    #[must_use]
    pub(crate) fn dismissals(mut self, count: u64) -> Self {
        self.dismissals = Some(count);
        self
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let state = window.use_keyed_state(id.clone(), cx, |_, cx| TriggerState {
            focus: cx.focus_handle(),
            bounds: Bounds::default(),
            hovered: false,
            dismissed: false,
            wanted: false,
            shown: false,
            dismissals: 0,
            open: None,
        });
        if let Some(count) = self.dismissals {
            state.update(cx, |s, _| {
                if s.dismissals != count {
                    s.dismissals = count;
                    s.dismissed = true;
                }
            });
        }
        let text_trigger = matches!(self.trigger, Some(Trigger::Text(_)));
        let focus = state.read(cx).focus.clone().tab_stop(text_trigger);
        let focused = focus.contains_focused(window, cx) && window.last_input_was_keyboard();
        let t = cx.tokens();
        let ring = ControlFocus {
            visible: is_focus_visible(&focus, window),
            handle: focus.clone(),
        }
        .ring(t, t.focus.outline_color, 0.0, 0.0);
        let underline = self.hover_indication.unwrap_or(text_trigger);
        let underline_color = t.color.border_emphasized.hsla();
        let offset = px(t.space.s1);

        let (content, placement, delay, enabled, open) = (
            self.content,
            self.placement,
            self.delay,
            self.enabled,
            self.open,
        );
        let on_open_change = self.on_open_change;
        let style = self.style;
        let sync = {
            let (state, id) = (state.clone(), id.clone());
            move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                let Some(layer) = TooltipLayer::of(window, cx) else {
                    return;
                };
                let (moved, wanted, asked) = state.update(cx, |s, _| {
                    let moved = s.bounds != bounds || s.open != open;
                    s.bounds = bounds;
                    s.open = open;
                    if !s.hovered && !focused {
                        s.dismissed = false;
                    }
                    let wanted = enabled && !s.dismissed && (s.hovered || focused);
                    let asked = (wanted != s.wanted).then_some(wanted);
                    s.wanted = wanted;
                    (moved, wanted, asked)
                });
                if let (Some(asked), Some(handler)) = (asked, on_open_change.as_ref()) {
                    handler(&asked, window, cx);
                }
                let show = open.unwrap_or(wanted);
                let (shown, dismissed) = {
                    let s = state.read(cx);
                    (s.shown, s.dismissed)
                };
                if show && (!shown || moved) {
                    let build = {
                        let (text, trigger, weak_layer, owner) = (
                            content.clone(),
                            state.downgrade(),
                            layer.downgrade(),
                            id.clone(),
                        );
                        move |_: &mut Window, cx: &mut App| -> AnyView {
                            let (text, trigger, layer, owner) = (
                                text.clone(),
                                trigger.clone(),
                                weak_layer.clone(),
                                owner.clone(),
                            );
                            cx.new(|_| TooltipContent {
                                text,
                                trigger,
                                layer,
                                owner,
                            })
                            .into()
                        }
                    };
                    let request = TooltipRequest::new(bounds, build)
                        .with_placement(placement.side(cx))
                        .with_offset(offset)
                        .with_show_delay(if open == Some(true) {
                            Duration::ZERO
                        } else {
                            delay
                        });
                    layer.update(cx, |layer, cx| layer.show(id.clone(), request, window, cx));
                    state.update(cx, |s, _| s.shown = true);
                } else if !show && shown {
                    layer.update(cx, |layer, cx| layer.hide(&id, dismissed, window, cx));
                    state.update(cx, |s, _| s.shown = false);
                }
            }
        };

        let hover = state.clone();
        let escape = state.clone();
        let press = state;
        div()
            .id(id)
            .relative()
            .flex()
            .track_focus(&focus)
            .on_hover(move |hovered, window, cx| {
                hover.update(cx, |s, _| s.hovered = *hovered);
                window.refresh();
            })
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" && escape.read(cx).shown {
                    escape.update(cx, |s, _| s.dismissed = true);
                    window.refresh();
                    cx.stop_propagation();
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // A press closes the tooltip until the pointer leaves
                // (`handlePointerDown` in `useTooltip.tsx`); a controlled
                // one hears that the user asks to close it.
                if press.read(cx).wanted {
                    press.update(cx, |s, _| s.dismissed = true);
                    window.refresh();
                }
                // A press on an element trigger leaves focus to what it
                // presses, rather than focusing the wrapper.
                if !text_trigger {
                    window.prevent_default();
                }
            })
            .when(underline, |this| {
                this.text_decoration_1()
                    .text_decoration_color(underline_color)
            })
            .map(|this| match self.trigger {
                Some(Trigger::Element(element)) => this.child(element),
                Some(Trigger::Text(text)) => this.child(text),
                None => this,
            })
            .child(
                canvas(
                    move |bounds, window, cx| sync(bounds, window, cx),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(ring)
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_builder() {
        let tooltip = Tooltip::new("hint", "Saves a copy")
            .trigger(div())
            .placement(TooltipPlacement::End)
            .delay(Duration::from_millis(50))
            .enabled(false)
            .open(true)
            .on_open_change(|_, _, _| {})
            .hover_indication(true);
        assert_eq!(tooltip.content.as_ref(), "Saves a copy");
        assert!(matches!(tooltip.trigger, Some(Trigger::Element(_))));
        assert_eq!(tooltip.placement, TooltipPlacement::End);
        assert_eq!(tooltip.delay, Duration::from_millis(50));
        assert!(!tooltip.enabled && tooltip.open == Some(true));
        assert!(tooltip.on_open_change.is_some() && tooltip.hover_indication == Some(true));
        let text = Tooltip::new("t", "Explained").text("Term");
        assert!(matches!(text.trigger, Some(Trigger::Text(ref t)) if t.as_ref() == "Term"));
    }
}
