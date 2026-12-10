//! Astryx's `SelectableCard`: a card that toggles between selected and not.

use std::{cell::Cell, rc::Rc};

use astryx_tokens::{Component, Property};
use gpui::{
    AnyElement, App, CursorStyle, ElementId, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement, Refineable as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, base, div, prelude::FluentBuilder as _, px,
};

use super::{
    AstryxValue as _, Card, CardVariant, Elevation, card::Pressable, focus::ControlFocus,
    focus::hover_group,
};
use crate::theme::ActiveTheme as _;

/// A selection change handler: the next selection, by reference.
type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A card that toggles between selected and unselected, as Astryx's
/// `SelectableCard`: a click on its surface, or Space or Enter while it has
/// focus, reports the opposite of `selected`. A selected card shows a 2px
/// inset ring, and the default variant's border, in the accent color (a hue
/// variant's border color for a hue). A click on a control inside it keeps
/// to that control. Assistive technology announces it as a checkbox.
///
/// ```no_run
/// # use gpui_astryx::{ParentElement as _, SelectableCard};
/// SelectableCard::new("plan-pro", "Pro plan")
///     .selected(true)
///     .on_change(|selected, _, _| println!("{selected}"))
///     .child("Pro plan");
/// ```
#[derive(IntoElement)]
pub struct SelectableCard {
    id: ElementId,
    label: SharedString,
    selected: bool,
    on_change: Option<ChangeHandler>,
    disabled: bool,
    variant: CardVariant,
    elevation: Elevation,
    padding: Option<f32>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl SelectableCard {
    /// A card named `label` for assistive technology.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            selected: false,
            on_change: None,
            disabled: false,
            variant: CardVariant::Default,
            elevation: Elevation::None,
            padding: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Whether the card is selected (controlled).
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Reports the next selection when the card is toggled.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// A disabled card dims and ignores toggles but keeps its tab stop.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: CardVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The resting shadow depth; the selection ring composes over it.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Padding in pixels. Defaults to the theme's card padding.
    #[must_use]
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }
}

impl Styled for SelectableCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for SelectableCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Astryx's disabled card opacity.
const DISABLED_OPACITY: f32 = 0.5;

impl RenderOnce for SelectableCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        let card_props = [
            ("variant", self.variant.astryx_name()),
            ("elevation", self.elevation.astryx_name()),
        ];
        let corners = t
            .component(Component::Card, &card_props)
            .edges(Property::BorderRadius)
            .unwrap_or([t.radius.container; 4]);
        let ring = self.selected.then_some(match self.variant {
            CardVariant::Default | CardVariant::Transparent | CardVariant::Muted => c.accent,
            CardVariant::Blue => c.border_blue,
            CardVariant::Cyan => c.border_cyan,
            CardVariant::Gray => c.border_gray,
            CardVariant::Green => c.border_green,
            CardVariant::Orange => c.border_orange,
            CardVariant::Pink => c.border_pink,
            CardVariant::Purple => c.border_purple,
            CardVariant::Red => c.border_red,
            CardVariant::Teal => c.border_teal,
            CardVariant::Yellow => c.border_yellow,
        });
        // A disabled card keeps its tab stop and its outline.
        let focus = ControlFocus::new(&self.id, false, window, cx);
        // Whether the press a click ends began on a focusable control inside
        // the card (see `ClickableCard`).
        let nested = window
            .use_keyed_state((self.id.clone(), "nested-press"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let group = hover_group("selectable-card", &self.id);
        let enabled = !self.disabled;
        let next = !self.selected;
        let change = self.on_change.filter(|_| enabled);
        // The card's tab stop, announced as a checkbox with the card's
        // selection (Astryx's visually hidden `<input type="checkbox">`).
        let input = base::Checkbox::new((self.id.clone(), "input"))
            .checked(self.selected)
            .track_focus(&focus.handle)
            .accessibility_label(self.label.clone())
            .absolute()
            .top_0()
            .left_0()
            .size(px(1.0))
            .overflow_hidden()
            .when_some(change.clone(), |this, change| {
                this.on_change(move |_, _, window, cx| change(&next, window, cx))
            });
        let selected = if self.selected { "true" } else { "false" };
        let card = Card::new()
            .variant(self.variant)
            .elevation(self.elevation)
            .when_some(self.padding, Card::padding)
            .selected(ring)
            .flex_grow(1.0)
            .when(enabled, |card| {
                card.pressable(Pressable {
                    group: group.clone(),
                    target: (
                        Component::SelectableCard,
                        vec![
                            ("variant", self.variant.astryx_name()),
                            ("selected", selected),
                        ],
                    ),
                    emphasize_border: false,
                    inherit_radius: true,
                })
            })
            .children(self.children);
        div()
            .id(self.id.clone())
            .group(group)
            .relative()
            .flex()
            .flex_col()
            .when(enabled, |this| this.cursor(CursorStyle::PointingHand))
            .when_some(change, |this, change| {
                let pressed = nested.clone();
                this.on_mouse_down(MouseButton::Left, move |_, window, _| {
                    pressed.set(window.default_prevented());
                })
                .on_click(move |_, window, cx| {
                    if !nested.get() {
                        change(&next, window, cx);
                    }
                })
            })
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY))
            // First, so it is the card's tab stop ahead of any control inside.
            .child(input)
            .child(card)
            .children(focus.ring_edges(t, t.focus.outline_color, corners, [0.0; 4]))
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectable_card_builder() {
        let card = SelectableCard::new("c", "Pro plan")
            .selected(true)
            .on_change(|_, _, _| {})
            .disabled(true)
            .variant(CardVariant::Blue)
            .elevation(Elevation::Low)
            .padding(8.0)
            .child("content");
        assert_eq!(card.label.as_ref(), "Pro plan");
        assert!(card.selected);
        assert!(card.on_change.is_some());
        assert!(card.disabled);
        assert_eq!(card.variant, CardVariant::Blue);
        assert_eq!(card.elevation, Elevation::Low);
        assert_eq!(card.padding, Some(8.0));
        assert_eq!(card.children.len(), 1);
    }
}
