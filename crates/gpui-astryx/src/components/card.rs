use gpui::{
    AnyElement, App, IntoElement, ParentElement, Refineable as _, RenderOnce, StyleRefinement,
    Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::Elevation;
use crate::theme::{ActiveTheme as _, ColorExt as _, shadows};

/// The background of a [`Card`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CardVariant {
    /// The card background with a border.
    #[default]
    Default,
    Transparent,
    Muted,
    Blue,
    Cyan,
    Gray,
    Green,
    Orange,
    Pink,
    Purple,
    Red,
    Teal,
    Yellow,
}

/// A container for one self-contained item.
#[derive(IntoElement)]
pub struct Card {
    variant: CardVariant,
    elevation: Elevation,
    padding: Option<f32>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Card {
    pub fn new() -> Self {
        Self {
            variant: CardVariant::default(),
            elevation: Elevation::None,
            padding: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: CardVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Padding in pixels. Defaults to the spacing scale's step 4.
    #[must_use]
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = Some(padding);
        self
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        let bg = match self.variant {
            CardVariant::Default => Some(c.background_card),
            CardVariant::Transparent => None,
            CardVariant::Muted => Some(c.background_muted),
            CardVariant::Blue => Some(c.background_blue),
            CardVariant::Cyan => Some(c.background_cyan),
            CardVariant::Gray => Some(c.background_gray),
            CardVariant::Green => Some(c.background_green),
            CardVariant::Orange => Some(c.background_orange),
            CardVariant::Pink => Some(c.background_pink),
            CardVariant::Purple => Some(c.background_purple),
            CardVariant::Red => Some(c.background_red),
            CardVariant::Teal => Some(c.background_teal),
            CardVariant::Yellow => Some(c.background_yellow),
        };
        let style = self.style;
        div()
            .flex()
            .flex_col()
            .p(px(self.padding.unwrap_or(t.space.s4)))
            .rounded(px(t.radius.container))
            .when_some(bg, |this, bg| this.bg(bg.hsla()))
            .when(self.variant == CardVariant::Default, |this| {
                this.border(px(t.size.border_width))
                    .border_color(c.border.hsla())
            })
            .shadow(shadows(self.elevation.layers(t)))
            .children(self.children)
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
    fn card_builder() {
        let card = Card::new()
            .variant(CardVariant::Muted)
            .elevation(Elevation::Low)
            .padding(8.0)
            .child("content");
        assert_eq!(card.variant, CardVariant::Muted);
        assert_eq!(card.elevation, Elevation::Low);
        assert_eq!(card.padding, Some(8.0));
        assert_eq!(card.children.len(), 1);
    }
}
