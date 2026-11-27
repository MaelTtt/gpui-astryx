use gpui::{
    App, Div, IntoElement, ParentElement as _, Refineable as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    AstryxStyled as _,
    components::astryx_values,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The contrast of a [`Divider`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DividerVariant {
    #[default]
    Subtle,
    Strong,
}

astryx_values!(DividerVariant { Subtle => "subtle", Strong => "strong" });

/// A rule that separates content, optionally labelled.
#[derive(IntoElement)]
pub struct Divider {
    vertical: bool,
    variant: DividerVariant,
    label: Option<SharedString>,
    style: StyleRefinement,
}

impl Divider {
    pub fn horizontal() -> Self {
        Self {
            vertical: false,
            variant: DividerVariant::default(),
            label: None,
            style: StyleRefinement::default(),
        }
    }

    pub fn vertical() -> Self {
        Self {
            vertical: true,
            ..Self::horizontal()
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: DividerVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl Styled for Divider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Divider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let t = cx.tokens();
        let color = match self.variant {
            DividerVariant::Subtle => t.color.border,
            DividerVariant::Strong => t.color.border_emphasized,
        }
        .hsla();
        let width = px(t.size.border_width);
        let vertical = self.vertical;
        let rule = move || -> Div {
            div()
                .flex_1()
                .bg(color)
                .when(vertical, |this| this.w(width))
                .when(!vertical, |this| this.h(width))
        };
        let style = self.style;
        div()
            .flex()
            .items_center()
            .when(vertical, |this| this.flex_col().h_full())
            .when(!vertical, |this| this.w_full())
            .child(rule())
            .when_some(self.label, |this, label| {
                this.child(
                    div()
                        .when(vertical, |this| this.py(px(t.space.s3)))
                        .when(!vertical, |this| this.px(px(t.space.s3)))
                        .font_stack(theme.body_font())
                        .type_style(&t.text.supporting)
                        .text_color(t.color.text_secondary.hsla())
                        .child(label),
                )
                .child(rule())
            })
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
    fn divider_builder() {
        let divider = Divider::vertical()
            .variant(DividerVariant::Strong)
            .label("or");
        assert!(divider.vertical);
        assert_eq!(divider.variant, DividerVariant::Strong);
        assert_eq!(divider.label.as_deref(), Some("or"));
        assert!(!Divider::horizontal().vertical);
    }
}
