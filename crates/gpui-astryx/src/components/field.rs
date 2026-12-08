use astryx_tokens::{Component, Property, Tokens};
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::{
    AstryxValue as _, Button, ButtonVariant, ElementSize, InfoTip, InputStatusType, astryx_values,
    icon::{Glyph, current_color_icon, icon},
};
use crate::{
    AstryxStyled as _,
    i18n::{MessageArg, translate},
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

    /// Astryx's `@astryx.field.optional` and `.required` messages.
    fn text(self, cx: &App) -> Option<SharedString> {
        let key = match self {
            Self::Unmarked => return None,
            Self::Optional => "@astryx.field.optional",
            Self::Required => "@astryx.field.required",
        };
        Some(translate(cx, key, &[]))
    }
}

/// Astryx's `InputClearButton` height (`Field/InputClearButton.tsx`).
pub(crate) const CLEAR_BUTTON_HEIGHT: f32 = 20.0;

/// Astryx's `InputClearButton`: a small ghost button with the close glyph
/// that empties a field, named by `label`. A press on it does not reach
/// the field's frame; `on_clear` runs on its click, and should give the
/// field its focus back.
pub(crate) fn clear_button(
    id: ElementId,
    label: SharedString,
    on_clear: impl Fn(&mut Window, &mut App) + 'static,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rem = f32::from(window.rem_size());
    let icons = &cx.theme().astryx().icons;
    let close = icon(Glyph::Close.of(icons), rem, t.color.icon_secondary.hsla());
    let tooltip = translate(cx, "@astryx.inputClearButton.tooltip", &[]);
    // A press stays out of the field's frame, which would take focus on it,
    // as Astryx's `preventDefault` on `mousedown` keeps focus where it is.
    div()
        .flex()
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            Button::new(id, label)
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .icon_only(true)
                .icon(close)
                .tooltip(tooltip)
                .w(px(CLEAR_BUTTON_HEIGHT))
                .h(px(CLEAR_BUTTON_HEIGHT))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_clear(window, cx);
                }),
        )
        .into_any_element()
}
/// How a field's status message is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FieldStatusVariant {
    /// Overlaps the lower corners of a bordered input.
    #[default]
    Attached,
    /// Separate rounded box with a leading status icon below the control.
    Detached,
    /// Message is exposed in a tooltip on the control's status icon.
    Tooltip,
}

astryx_values!(FieldStatusVariant {
    Attached => "attached",
    Detached => "detached",
    Tooltip => "tooltip",
});

/// A status message attached under a bordered control, as Astryx's
/// `FieldStatus` with `variant="attached"` draws it.
pub(crate) struct AttachedStatus {
    pub status: InputStatusType,
    pub message: SharedString,
    /// How far the box reaches up behind the control: half the control's
    /// size, the largest corner radius it can show (`--_field-status-overlap`).
    pub overlap: f32,
}

/// Either an attached or detached `FieldStatus` box.
pub(crate) enum FieldStatusBox {
    Attached(AttachedStatus),
    Detached {
        status: InputStatusType,
        message: SharedString,
    },
}

/// Astryx's `Field`: a label, and an optional description under it, above a
/// control, with an optional status message under the control. With
/// `label_hidden` only the control (and status) is drawn; the caller keeps
/// the label as the control's accessible name.
pub(crate) struct Field {
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub label_hidden: bool,
    pub disabled: bool,
    pub optionality: Optionality,
    pub status: Option<FieldStatusBox>,
    /// Help for an info button after the label (`labelTooltip`), with the
    /// button's id.
    pub label_tooltip: Option<(ElementId, SharedString)>,
    /// An icon before the label text (`labelIcon`), in the label's color.
    pub label_icon: Option<AnyElement>,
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
            label_icon: None,
        }
    }

    pub(crate) fn render(self, control: impl IntoElement, cx: &App) -> Div {
        let t = cx.tokens();
        let (control, detached) = match self.status {
            None => (control.into_any_element(), None),
            // The message box comes first so the control paints over the
            // part it reaches behind; the reversed column still shows it
            // below.
            Some(FieldStatusBox::Attached(status)) => (
                div()
                    .flex()
                    .flex_col_reverse()
                    .child(attached_status(status, cx))
                    .child(control)
                    .into_any_element(),
                None,
            ),
            Some(FieldStatusBox::Detached { status, message }) => (
                control.into_any_element(),
                Some(detached_status(status, message, t.space.s1, cx)),
            ),
        };
        // Astryx's `FieldLabel` puts the info button beside the label, not
        // in it, so a press on it does not reach the control.
        let info_tip = self.label_tooltip.map(|(id, help)| {
            let name = translate(
                cx,
                "@astryx.field.labelTooltip",
                &[("label", MessageArg::from(self.label.clone()))],
            );
            InfoTip::new(id, help)
                .label(name)
                .hidden_until_focus(self.label_hidden)
        });
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .map(|this| {
                if self.label_hidden {
                    return this.children(info_tip);
                }
                let label = marked_field_label(
                    self.label,
                    self.disabled,
                    self.optionality,
                    self.label_icon,
                    cx,
                );
                let label = match info_tip {
                    Some(info_tip) => div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s1))
                        .child(label)
                        .child(info_tip),
                    None => label,
                };
                this.gap(px(t.space.s1)).child(
                    div()
                        .flex()
                        .flex_col()
                        .child(label)
                        .when_some(self.description, |this, description| {
                            this.child(supporting_text(description, t, cx))
                        }),
                )
            })
            .child(control)
            .children(detached)
    }
}

/// The visible label beside a checkbox or switch, or above a field, as
/// Astryx's `FieldLabel` draws it: label type in semibold, primary text,
/// disabled text when the control is disabled (the control's own dimming
/// does not reach it). Its optionality marker stays in supporting type and
/// the secondary color when the label is disabled; an icon before the text
/// (`labelIcon`) takes the label's color.
pub(crate) fn marked_field_label(
    label: SharedString,
    disabled: bool,
    optionality: Optionality,
    icon: Option<AnyElement>,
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
        .map(|this| {
            let marker = optionality.text(cx);
            if marker.is_none() && icon.is_none() {
                return this.child(label);
            }
            // Astryx's label is a flex row; its marker span starts with
            // " ∙ ", whose leading space collapses at the start of the span.
            this.flex()
                .items_center()
                .gap(px(t.space.s1))
                .children(icon)
                .child(label)
                .when_some(marker, |this, marker| {
                    this.child(
                        div()
                            .type_style(&t.text.supporting)
                            .font_weight(FontWeight(t.font.weight.normal))
                            .text_color(t.color.text_secondary.hsla())
                            .child(format!("∙ {marker}")),
                    )
                })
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

pub(crate) fn attached_status(status: AttachedStatus, cx: &App) -> Div {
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

/// Astryx's detached `FieldStatus`: a rounded box with the status icon,
/// `margin_top` below the control.
pub(crate) fn detached_status(
    status: InputStatusType,
    message: SharedString,
    margin_top: f32,
    cx: &App,
) -> Div {
    let t = cx.tokens();
    let c = &t.color;
    let (fill, on_fill, glyph) = match status {
        InputStatusType::Warning => (c.warning_muted, c.on_warning_muted, Glyph::Warning),
        InputStatusType::Error => (c.error_muted, c.on_error_muted, Glyph::Error),
        InputStatusType::Success => (c.success_muted, c.on_success_muted, Glyph::Success),
    };
    let props = [("type", status.astryx_name()), ("variant", "detached")];
    let themed = t.component(Component::FieldStatus, &props);
    let on_fill = themed.color(Property::Color, on_fill).unwrap_or(on_fill);
    let fill = themed
        .color(Property::BackgroundColor, on_fill)
        .unwrap_or(fill);
    let icon_props = [("type", status.astryx_name())];
    let icon_themed = t.component(Component::FieldStatusIcon, &icon_props);
    let icon_color = icon_themed
        .color(Property::Color, on_fill)
        .unwrap_or(on_fill);
    let icon_size = icon_themed.length(Property::FontSize).unwrap_or(16.0);
    let icons = &cx.theme().astryx().icons;
    div()
        .mt(px(margin_top))
        .py(px(t.space.s2))
        .px(px(t.space.s2))
        .rounded(px(t.radius.element))
        .bg(fill.hsla())
        .text_color(on_fill.hsla())
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.supporting)
        .font_weight(FontWeight(t.font.weight.normal))
        .flex()
        .items_start()
        .gap(px(t.space.s1))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(t.text.supporting.line_height()))
                .text_color(icon_color.hsla())
                .child(current_color_icon(glyph.of(icons), icon_size, 0.0)),
        )
        .child(div().flex_1().min_w_0().child(message))
}
