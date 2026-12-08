use std::sync::Arc;

use astryx_tokens::{Component, ComponentStyle, Property, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, FontFeatures, FontWeight, IntoElement, ParentElement as _, Refineable as _,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};

use crate::{
    AstryxStyled as _,
    components::{AstryxValue as _, astryx_values, truncate::truncated_line},
    theme::{ActiveTheme as _, ColorExt as _, FontStack, Theme},
};

/// The words an element shows, when it is plain text: a string, a [`Text`]
/// or a [`Heading`]. Components name themselves for assistive technology
/// with it where Astryx points `aria-labelledby` at such an element, which
/// GPUI's accessibility tree cannot.
pub(crate) fn plain_text(element: &dyn std::any::Any) -> Option<SharedString> {
    if let Some(text) = element.downcast_ref::<SharedString>() {
        Some(text.clone())
    } else if let Some(text) = element.downcast_ref::<&'static str>() {
        Some(SharedString::new_static(text))
    } else if let Some(text) = element.downcast_ref::<String>() {
        Some(text.clone().into())
    } else if let Some(text) = element.downcast_ref::<Text>() {
        Some(text.content.clone())
    } else {
        element
            .downcast_ref::<Heading>()
            .map(|heading| heading.content.clone())
    }
}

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
    /// Keep the parent's font, size, line height and weight.
    Inherit,
}

astryx_values!(TextRole { Body => "body", Large => "large", Label => "label", Supporting => "supporting", Code => "code", Display1 => "display-1", Display2 => "display-2", Display3 => "display-3", Inherit => "inherit" });

impl TextRole {
    /// `None` for [`TextRole::Inherit`].
    fn style(self, t: &Tokens) -> Option<TypeStyle> {
        Some(match self {
            Self::Body => t.text.body,
            Self::Large => t.text.large,
            Self::Label => t.text.label,
            Self::Supporting => t.text.supporting,
            Self::Code => t.text.code,
            Self::Display1 => t.text.display_1,
            Self::Display2 => t.text.display_2,
            Self::Display3 => t.text.display_3,
            Self::Inherit => return None,
        })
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
    /// Placeholder text; Astryx draws it in the secondary text color.
    Placeholder,
    /// Keep the parent's color.
    Inherit,
}

astryx_values!(TextColor { Primary => "primary", Secondary => "secondary", Disabled => "disabled", Accent => "accent", Placeholder => "placeholder", Inherit => "inherit" });

/// A font weight by Astryx's `TextWeight` name, read from the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextWeight {
    Normal,
    Medium,
    Semibold,
    Bold,
}

astryx_values!(TextWeight { Normal => "normal", Medium => "medium", Semibold => "semibold", Bold => "bold" });

impl TextWeight {
    pub(crate) fn of(self, t: &Tokens) -> FontWeight {
        let w = &t.font.weight;
        FontWeight(match self {
            Self::Normal => w.normal,
            Self::Medium => w.medium,
            Self::Semibold => w.semibold,
            Self::Bold => w.bold,
        })
    }
}

/// A type style with a theme's `text` or `heading` rule applied: its font
/// family, size, weight and line height.
/// A font size by Astryx's `TextSize` name, from the `--font-size-*`
/// tokens. It replaces the type's size and keeps its line height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextSize {
    S4xs,
    S3xs,
    S2xs,
    Xsm,
    Sm,
    Base,
    Lg,
    Xl,
    S2xl,
    S3xl,
    S4xl,
}

astryx_values!(TextSize { S4xs => "4xs", S3xs => "3xs", S2xs => "2xs", Xsm => "xsm", Sm => "sm", Base => "base", Lg => "lg", Xl => "xl", S2xl => "2xl", S3xl => "3xl", S4xl => "4xl" });

impl TextSize {
    pub(crate) fn of(self, t: &Tokens) -> f32 {
        let s = &t.font.size;
        match self {
            Self::S4xs => s.s4xs,
            Self::S3xs => s.s3xs,
            Self::S2xs => s.s2xs,
            Self::Xsm => s.xs,
            Self::Sm => s.sm,
            Self::Base => s.base,
            Self::Lg => s.lg,
            Self::Xl => s.xl,
            Self::S2xl => s.s2xl,
            Self::S3xl => s.s3xl,
            Self::S4xl => s.s4xl,
        }
    }
}

/// How a [`Text`]'s lines align in its width (Astryx's `justify`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextJustify {
    #[default]
    Start,
    Center,
    End,
}

astryx_values!(TextJustify { Start => "start", Center => "center", End => "end" });

fn themed_type(
    style: &ComponentStyle<'_>,
    theme: &Theme,
    font: &FontStack,
    base: TypeStyle,
) -> (FontStack, TypeStyle) {
    let font = style
        .families(Property::FontFamily)
        .map_or_else(|| font.clone(), |families| theme.font_stack(families));
    let type_style = TypeStyle {
        size: style.length(Property::FontSize).unwrap_or(base.size),
        weight: style.number(Property::FontWeight).unwrap_or(base.weight),
        leading: style.number(Property::LineHeight).unwrap_or(base.leading),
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
    weight: Option<TextWeight>,
    /// Astryx's `size` override, which a theme rule also reads.
    size: Option<TextSize>,
    justify: TextJustify,
    max_lines: usize,
    strikethrough: bool,
    tabular_numbers: bool,
    style: StyleRefinement,
    /// Drawn over the text in its style, as a link's underline.
    overlay: Option<AnyElement>,
}

impl Text {
    /// Body text.
    pub fn new(content: impl Into<SharedString>) -> Self {
        Self {
            content: content.into(),
            role: TextRole::Body,
            color: None,
            weight: None,
            size: None,
            justify: TextJustify::Start,
            max_lines: 0,
            strikethrough: false,
            tabular_numbers: false,
            style: StyleRefinement::default(),
            overlay: None,
        }
    }

    /// A font size from Astryx's scale over the role's and a theme's,
    /// keeping the line height.
    #[must_use]
    pub fn size(mut self, size: TextSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Align the lines start, center or end in the text's width.
    #[must_use]
    pub fn justify(mut self, justify: TextJustify) -> Self {
        self.justify = justify;
        self
    }

    /// Show at most this many lines, the last ending in an ellipsis when
    /// the text is cut; 0 (the default) shows every line. One line keeps
    /// the text on a single line.
    #[must_use]
    pub fn max_lines(mut self, lines: usize) -> Self {
        self.max_lines = lines;
        self
    }

    /// Draw a line through the text.
    #[must_use]
    pub fn strikethrough(mut self, strikethrough: bool) -> Self {
        self.strikethrough = strikethrough;
        self
    }

    /// Give every digit the same width (`tabular-nums`), so numbers line
    /// up in columns.
    #[must_use]
    pub fn tabular_numbers(mut self, tabular: bool) -> Self {
        self.tabular_numbers = tabular;
        self
    }

    #[must_use]
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// The color role. Defaults to secondary for supporting text, inherit
    /// for inherited text and primary otherwise, as in Astryx.
    #[must_use]
    pub fn color(mut self, color: TextColor) -> Self {
        self.color = Some(color);
        self
    }

    /// An element laid over the text, which paints in the text's style.
    #[must_use]
    pub(crate) fn overlay(mut self, overlay: AnyElement) -> Self {
        self.overlay = Some(overlay);
        self
    }

    /// Override the role's weight.
    #[must_use]
    pub fn weight(mut self, weight: TextWeight) -> Self {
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
            TextRole::Inherit => TextColor::Inherit,
            _ => TextColor::Primary,
        });
        let mut props = vec![
            ("type", self.role.astryx_name()),
            ("color", color.astryx_name()),
        ];
        if let Some(size) = self.size {
            props.push(("size", size.astryx_name()));
        }
        let themed = t.component(Component::Text, &props);
        // An explicit size outranks a theme's `text` rule for the type, as
        // on Astryx web; the rule's line height stays.
        let typed = self.role.style(t).map(|base| {
            let (font, type_style) = themed_type(&themed, theme, font, base);
            match self.size {
                Some(size) => (
                    font,
                    TypeStyle {
                        size: size.of(t),
                        ..type_style
                    },
                ),
                None => (font, type_style),
            }
        });
        let color = match color {
            TextColor::Primary => Some(t.color.text_primary),
            TextColor::Secondary | TextColor::Placeholder => Some(t.color.text_secondary),
            TextColor::Disabled => Some(t.color.text_disabled),
            TextColor::Accent => Some(t.color.text_accent),
            TextColor::Inherit => None,
        };
        let style = self.style;
        div()
            .when_some(typed, |this, (font, type_style)| {
                this.font_stack(&font).type_style(&type_style)
            })
            .when_some(self.weight, |this, weight| this.font_weight(weight.of(t)))
            .when_some(color, |this, color| this.text_color(color.hsla()))
            .map(|this| match self.justify {
                TextJustify::Start => this,
                TextJustify::Center => this.text_center(),
                TextJustify::End => this.text_right(),
            })
            .when(self.strikethrough, |this| this.line_through())
            .when(self.tabular_numbers, |this| {
                this.font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
            })
            .map(|this| match self.max_lines {
                0 => this.child(self.content),
                1 => this.overflow_hidden().child(truncated_line(self.content)),
                lines => this.line_clamp(lines).text_ellipsis().child(self.content),
            })
            .when_some(self.overlay, |this, overlay| this.relative().child(overlay))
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
        let themed = t.component(Component::Heading, &props);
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
            .weight(TextWeight::Bold)
            .size(TextSize::Lg)
            .max_lines(2);
        assert_eq!(text.role, TextRole::Code);
        assert_eq!(text.color, Some(TextColor::Secondary));
        assert_eq!(text.weight, Some(TextWeight::Bold));
        assert_eq!(text.size, Some(TextSize::Lg));
        assert_eq!(text.max_lines, 2);
    }

    #[test]
    fn plain_text_reads_strings_text_and_headings() {
        assert_eq!(plain_text(&"Recent").as_deref(), Some("Recent"));
        assert_eq!(
            plain_text(&String::from("Recent")).as_deref(),
            Some("Recent")
        );
        assert_eq!(plain_text(&Text::new("Recent")).as_deref(), Some("Recent"));
        assert_eq!(
            plain_text(&Heading::new(3, "Recent")).as_deref(),
            Some("Recent")
        );
        assert_eq!(plain_text(&div()), None);
    }

    #[test]
    fn heading_level_is_clamped() {
        assert_eq!(Heading::new(0, "a").level, 1);
        assert_eq!(Heading::new(9, "a").level, 6);
    }
}
