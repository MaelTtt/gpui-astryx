use astryx_tokens::{Component, Property, Tokens};
use gpui::{
    App, Div, ElementId, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, prelude::FluentBuilder as _, px,
};

use super::{AstryxValue as _, InputStatusType, info_tip::InfoTip};
use crate::{
    AstryxStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The marker Astryx's `FieldLabel` shows after a label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Optionality {
    #[default]
    Unmarked,
    Optional,
    Required,
}

impl Optionality {
    /// `isOptional` takes precedence over `isRequired`, as in Astryx.
    pub(crate) fn new(optional: bool, required: bool) -> Self {
        if optional {
            Self::Optional
        } else if required {
            Self::Required
        } else {
            Self::Unmarked
        }
    }

    /// Astryx's English `@astryx.field.optional` and `.required` strings.
    fn text(self) -> Option<&'static str> {
        match self {
            Self::Unmarked => None,
            Self::Optional => Some("Optional"),
            Self::Required => Some("Required"),
        }
    }
}

/// A status message attached under a bordered control, as Astryx's
/// `FieldStatus` with `variant="attached"` draws it.
pub(crate) struct AttachedStatus {
    pub status: InputStatusType,
    pub message: SharedString,
    /// How far the box reaches up behind the control: half the control's
    /// size, the largest corner radius it can show (`--_field-status-overlap`).
    pub overlap: f32,
}

/// Astryx's `Field`: a label, and an optional description under it, above a
/// control, with an optional status message attached under the control. With
/// `label_hidden` only the control (and status) is drawn; the caller keeps
/// the label as the control's accessible name.
pub(crate) struct Field {
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub label_hidden: bool,
    pub disabled: bool,
    pub optionality: Optionality,
    pub status: Option<AttachedStatus>,
    /// Help an info button after the label reveals (`labelTooltip`), with
    /// the button's id.
    pub label_tooltip: Option<(ElementId, SharedString)>,
}

impl Field {
    pub(crate) fn new(label: SharedString) -> Self {
        Self {
            label,
            description: None,
            label_hidden: false,
            disabled: false,
            optionality: Optionality::Unmarked,
            status: None,
            label_tooltip: None,
        }
    }

    pub(crate) fn render(self, control: impl IntoElement, cx: &App) -> Div {
        let t = cx.tokens();
        let control = match self.status {
            None => control.into_any_element(),
            // The message box comes first so the control paints over the
            // part it reaches behind; the reversed column still shows it
            // below.
            Some(status) => div()
                .flex()
                .flex_col_reverse()
                .child(attached_status(status, cx))
                .child(control)
                .into_any_element(),
        };
        let label = self.label;
        // `FieldLabel`'s row: the label, then its info button.
        let label_row = |row: Div| match self.label_tooltip {
            None => row,
            Some((id, help)) => div()
                .flex()
                .items_center()
                .gap(px(t.space.s1))
                .child(row)
                .child(InfoTip::new(id, help, format!("About {label}"))),
        };
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .when(!self.label_hidden, |this| {
                this.gap(px(t.space.s1)).child(
                    div()
                        .flex()
                        .flex_col()
                        .child(label_row(marked_field_label(
                            label.clone(),
                            self.disabled,
                            self.optionality,
                            cx,
                        )))
                        .when_some(self.description, |this, description| {
                            this.child(supporting_text(description, t, cx))
                        }),
                )
            })
            .child(control)
    }
}

/// The visible label beside a checkbox or switch, or above a field, as
/// Astryx's `FieldLabel` draws it: label type in semibold, primary text,
/// disabled text when the control is disabled. The control's own dimming
/// does not reach it.
pub(crate) fn field_label(label: SharedString, disabled: bool, cx: &App) -> Div {
    marked_field_label(label, disabled, Optionality::Unmarked, cx)
}

/// [`field_label`] with its optionality marker, which stays in supporting
/// type and the secondary color when the label is disabled.
fn marked_field_label(
    label: SharedString,
    disabled: bool,
    optionality: Optionality,
    cx: &App,
) -> Div {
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
        .map(|this| match optionality.text() {
            None => this.child(label),
            // Astryx's label is a flex row; its marker span starts with
            // " ∙ ", whose leading space collapses at the start of the span.
            Some(marker) => this
                .flex()
                .items_center()
                .gap(px(t.space.s1))
                .child(label)
                .child(
                    div()
                        .type_style(&t.text.supporting)
                        .font_weight(FontWeight(t.font.weight.normal))
                        .text_color(t.color.text_secondary.hsla())
                        .child(format!("∙ {marker}")),
                ),
        })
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

fn attached_status(status: AttachedStatus, cx: &App) -> Div {
    let t = cx.tokens();
    let c = &t.color;
    let (fill, on_fill) = match status.status {
        InputStatusType::Warning => (c.warning_muted, c.on_warning_muted),
        InputStatusType::Error => (c.error_muted, c.on_error_muted),
        InputStatusType::Success => (c.success_muted, c.on_success_muted),
    };
    let props = [
        ("type", status.status.astryx_name()),
        ("variant", "attached"),
    ];
    let themed = t.component(Component::FieldStatus, &props);
    let on_fill = themed.color(Property::Color, on_fill).unwrap_or(on_fill);
    let fill = themed
        .color(Property::BackgroundColor, on_fill)
        .unwrap_or(fill);
    let radius = t.radius.element;
    div()
        .mt(px(-status.overlap))
        .pt(px(status.overlap + t.space.s2))
        .pb(px(t.space.s2))
        .px(px(t.space.s2))
        .rounded_bl(px(radius))
        .rounded_br(px(radius))
        .bg(fill.hsla())
        .text_color(on_fill.hsla())
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.supporting)
        .font_weight(FontWeight(t.font.weight.normal))
        .child(status.message)
}
