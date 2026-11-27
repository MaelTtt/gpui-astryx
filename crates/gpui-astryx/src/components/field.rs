use astryx_tokens::Tokens;
use gpui::{
    App, Div, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    AstryxStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// Astryx's `Field`: a label, and an optional description under it, above a
/// control. With `label_hidden` only the control is drawn; the caller keeps
/// the label as the control's accessible name.
pub(crate) fn field(
    label: SharedString,
    description: Option<SharedString>,
    label_hidden: bool,
    disabled: bool,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    let t = cx.tokens();
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .when(!label_hidden, |this| {
            this.gap(px(t.space.s1)).child(
                div()
                    .flex()
                    .flex_col()
                    .child(field_label(label, disabled, cx))
                    .when_some(description, |this, description| {
                        this.child(supporting_text(description, t, cx))
                    }),
            )
        })
        .child(control)
}

/// The visible label beside a checkbox or switch, or above a field, as
/// Astryx's `FieldLabel` draws it: label type in semibold, primary text,
/// disabled text when the control is disabled. The control's own dimming
/// does not reach it.
pub(crate) fn field_label(label: SharedString, disabled: bool, cx: &App) -> Div {
    let theme = cx.theme();
    let t = cx.tokens();
    let color = if disabled {
        t.color.text_disabled
    } else {
        t.color.text_primary
    };
    div()
        .font_stack(theme.body_font())
        .type_style(&t.text.label)
        .font_weight(FontWeight(t.font.weight.semibold))
        .text_color(color.hsla())
        .child(label)
}

/// Supporting text in the secondary color, as Astryx draws descriptions.
/// `t` may be scoped to a theme rule.
pub(crate) fn supporting_text(text: SharedString, t: &Tokens, cx: &App) -> Div {
    div()
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.supporting)
        .font_weight(FontWeight(t.font.weight.normal))
        .text_color(t.color.text_secondary.hsla())
        .child(text)
}
