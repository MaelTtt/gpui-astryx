use astryx_tokens::TypeStyle;
use gpui::{
    App, IntoElement, ParentElement as _, Refineable as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::{ThemedBox, themed_padding_inline};
use crate::{
    AstryxStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The color of a [`Badge`]: a status or a decorative hue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BadgeVariant {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Error,
    Blue,
    Cyan,
    Green,
    Orange,
    Pink,
    Purple,
    Red,
    Teal,
    Yellow,
}

impl BadgeVariant {
    /// The Astryx `variant` prop value.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Blue => "blue",
            Self::Cyan => "cyan",
            Self::Green => "green",
            Self::Orange => "orange",
            Self::Pink => "pink",
            Self::Purple => "purple",
            Self::Red => "red",
            Self::Teal => "teal",
            Self::Yellow => "yellow",
        }
    }
}

/// A small pill that labels status or a count.
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    variant: BadgeVariant,
    style: StyleRefinement,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::default(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl Styled for Badge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let t = cx.tokens();
        let c = &t.color;
        let (bg, fg) = match self.variant {
            BadgeVariant::Neutral => (c.neutral, c.text_primary),
            BadgeVariant::Info => (c.info, c.on_info),
            BadgeVariant::Success => (c.success, c.on_success),
            BadgeVariant::Warning => (c.warning, c.on_warning),
            BadgeVariant::Error => (c.error, c.on_error),
            BadgeVariant::Blue => (c.background_blue, c.text_blue),
            BadgeVariant::Cyan => (c.background_cyan, c.text_cyan),
            BadgeVariant::Green => (c.background_green, c.text_green),
            BadgeVariant::Orange => (c.background_orange, c.text_orange),
            BadgeVariant::Pink => (c.background_pink, c.text_pink),
            BadgeVariant::Purple => (c.background_purple, c.text_purple),
            BadgeVariant::Red => (c.background_red, c.text_red),
            BadgeVariant::Teal => (c.background_teal, c.text_teal),
            BadgeVariant::Yellow => (c.background_yellow, c.text_yellow),
        };
        let props = [("variant", self.variant.name())];
        let themed = t.component("badge", &props);
        let fg = themed.color("color", fg).unwrap_or(fg);
        let bg = themed.color("background-color", fg).unwrap_or(bg);
        let frame = ThemedBox::new(&themed, t.radius.full, fg);
        let [pad_start, pad_end] = themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let [pad_top, pad_bottom] = themed.pair("padding-block").unwrap_or([0.0; 2]);
        let height = themed.length("height").unwrap_or(t.space.s5);
        let weight = themed.number("font-weight").unwrap_or(t.font.weight.medium);
        let style = self.style;
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(height))
            .pl(px(pad_start))
            .pr(px(pad_end))
            .pt(px(pad_top))
            .pb(px(pad_bottom))
            .gap(px(t.space.s1))
            .map(|this| frame.apply(this))
            .bg(bg.hsla())
            .text_color(fg.hsla())
            .font_stack(theme.body_font())
            .type_style(&TypeStyle {
                weight,
                ..t.text.supporting
            })
            .child(self.label)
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
    fn badge_builder() {
        let badge = Badge::new("New").variant(BadgeVariant::Teal);
        assert_eq!(badge.label.as_ref(), "New");
        assert_eq!(badge.variant, BadgeVariant::Teal);
    }
}
