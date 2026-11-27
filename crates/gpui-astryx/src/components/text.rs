use astryx_tokens::{ComponentStyle, Tokens, TypeStyle};
use gpui::{
    App, FontWeight, IntoElement, ParentElement as _, Refineable as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};

use crate::{
    AstryxStyled as _,
    theme::{ActiveTheme as _, ColorExt as _, FontStack, Theme},
};

/// The role of a run of [`Text`], each with its own Astryx type style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextRole {
    #[default]
    Body,
    Large,
    Label,
    Supporting,
    Code,
    Display1,
    Display2,
    Display3,
}

impl TextRole {
    /// The Astryx `type` prop value.
    fn name(self) -> &'static str {
        match self {
            Self::Body => "body",
            Self::Large => "large",
            Self::Label => "label",
            Self::Supporting => "supporting",
            Self::Code => "code",
            Self::Display1 => "display-1",
            Self::Display2 => "display-2",
            Self::Display3 => "display-3",
        }
    }

    fn style(self, t: &Tokens) -> TypeStyle {
        match self {
            Self::Body => t.text.body,
            Self::Large => t.text.large,
            Self::Label => t.text.label,
            Self::Supporting => t.text.supporting,
            Self::Code => t.text.code,
            Self::Display1 => t.text.display_1,
            Self::Display2 => t.text.display_2,
            Self::Display3 => t.text.display_3,
        }
    }
}

/// Text color roles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextColor {
    #[default]
    Primary,
    Secondary,
    Disabled,
    Accent,
    /// Keep the parent's color.
    Inherit,
}

impl TextColor {
    /// The Astryx `color` prop value.
    fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Disabled => "disabled",
            Self::Accent => "accent",
            Self::Inherit => "inherit",
        }
    }
}

/// A type style with a theme's `text` or `heading` rule applied: its font
/// family, size, weight and line height.
fn themed_type(
    style: &ComponentStyle<'_>,
    theme: &Theme,
    font: &FontStack,
    base: TypeStyle,
) -> (FontStack, TypeStyle) {
    let font = style
        .families("font-family")
        .map_or_else(|| font.clone(), |families| theme.font_stack(families));
    let type_style = TypeStyle {
        size: style.length("font-size").unwrap_or(base.size),
        weight: style.number("font-weight").unwrap_or(base.weight),
        leading: style.number("line-height").unwrap_or(base.leading),
    };
    (font, type_style)
}

/// Astryx text: a type style, a color role and an optional weight.
#[derive(IntoElement)]
pub struct Text {
    content: SharedString,
    role: TextRole,
    /// `None` for the role's default color.
    color: Option<TextColor>,
    weight: Option<FontWeight>,
    style: StyleRefinement,
}

impl Text {
    /// Body text.
    pub fn new(content: impl Into<SharedString>) -> Self {
        Self {
            content: content.into(),
            role: TextRole::Body,
            color: None,
            weight: None,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// The color role. Defaults to secondary for supporting text and
    /// primary otherwise, as in Astryx.
    #[must_use]
    pub fn color(mut self, color: TextColor) -> Self {
        self.color = Some(color);
        self
    }

    /// Override the role's weight.
    #[must_use]
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }
}

impl Styled for Text {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Text {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let t = cx.tokens();
        let font = match self.role {
            TextRole::Code => theme.code_font(),
            TextRole::Display1 | TextRole::Display2 | TextRole::Display3 => theme.heading_font(),
            _ => theme.body_font(),
        };
        let color = self.color.unwrap_or(match self.role {
            TextRole::Supporting => TextColor::Secondary,
            _ => TextColor::Primary,
        });
        let props = [("type", self.role.name()), ("color", color.name())];
        let themed = t.component("text", &props);
        let (font, type_style) = themed_type(&themed, theme, font, self.role.style(t));
        let color = match color {
            TextColor::Primary => Some(t.color.text_primary),
            TextColor::Secondary => Some(t.color.text_secondary),
            TextColor::Disabled => Some(t.color.text_disabled),
            TextColor::Accent => Some(t.color.text_accent),
            TextColor::Inherit => None,
        };
        let style = self.style;
        div()
            .font_stack(&font)
            .type_style(&type_style)
            .when_some(self.weight, |this, weight| this.font_weight(weight))
            .when_some(color, |this, color| this.text_color(color.hsla()))
            .child(self.content)
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

/// An Astryx heading, levels 1 (largest) to 6.
#[derive(IntoElement)]
pub struct Heading {
    level: u8,
    content: SharedString,
    style: StyleRefinement,
}

impl Heading {
    /// A heading; `level` is clamped to `1..=6`.
    pub fn new(level: u8, content: impl Into<SharedString>) -> Self {
        Self {
            level: level.clamp(1, 6),
            content: content.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Heading {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Heading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let t = cx.tokens();
        let (level, type_style) = match self.level {
            1 => ("1", t.text.heading_1),
            2 => ("2", t.text.heading_2),
            3 => ("3", t.text.heading_3),
            4 => ("4", t.text.heading_4),
            5 => ("5", t.text.heading_5),
            _ => ("6", t.text.heading_6),
        };
        let props = [("level", level)];
        let themed = t.component("heading", &props);
        let (font, type_style) = themed_type(&themed, theme, theme.heading_font(), type_style);
        let style = self.style;
        div()
            .font_stack(&font)
            .type_style(&type_style)
            .text_color(t.color.text_primary.hsla())
            .child(self.content)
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
    fn text_builder() {
        let text = Text::new("Hi")
            .role(TextRole::Code)
            .color(TextColor::Secondary)
            .weight(FontWeight::BOLD);
        assert_eq!(text.role, TextRole::Code);
        assert_eq!(text.color, Some(TextColor::Secondary));
        assert_eq!(text.weight, Some(FontWeight::BOLD));
    }

    #[test]
    fn heading_level_is_clamped() {
        assert_eq!(Heading::new(0, "a").level, 1);
        assert_eq!(Heading::new(9, "a").level, 6);
    }
}
