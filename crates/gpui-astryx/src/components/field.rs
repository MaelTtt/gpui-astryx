use gpui::{App, Div, FontWeight, ParentElement as _, SharedString, Styled as _, div};

use crate::{
    AstryxStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The visible label beside a checkbox or switch, as Astryx's `FieldLabel`
/// draws it: label type in semibold, primary text, disabled text when the
/// control is disabled. The control's own dimming does not reach it.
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
