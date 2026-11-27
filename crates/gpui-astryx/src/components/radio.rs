use std::rc::Rc;

use astryx_tokens::Tokens;
use gpui::{
    App, Axis, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::{
    ControlSize,
    field::field_label,
    focus::{focus_handle, focus_ring, is_focus_visible},
};
use crate::{
    AstryxStyled as _,
    scope::scoped_tokens,
    theme::{ActiveTheme as _, ColorExt as _},
};

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// One option of a [`RadioList`]: a value, the label shown for it, and an
/// optional description under the label.
#[derive(Clone, Debug)]
pub struct RadioListItem {
    value: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    disabled: bool,
}

impl RadioListItem {
    /// An option; `value` is what [`RadioList::on_change`] reports, `label`
    /// is shown next to the radio and is its accessible name.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            disabled: false,
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// An Astryx radio group: a group label and one radio per option, of which
/// at most one is selected.
///
/// Controlled: `on_change` reports the value of the option picked; store it
/// and pass it back through [`RadioList::value`] on the next render.
#[derive(IntoElement)]
pub struct RadioList {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    value: Option<SharedString>,
    items: Vec<RadioListItem>,
    orientation: Axis,
    size: ControlSize,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl RadioList {
    /// A radio group; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            value: None,
            items: Vec::new(),
            orientation: Axis::Vertical,
            size: ControlSize::default(),
            disabled: false,
            on_change: None,
        }
    }

    /// The selected option's value. With none, or a value no option has,
    /// nothing is selected.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[must_use]
    pub fn item(mut self, item: RadioListItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = RadioListItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Supporting text under the group label.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Lay the options out in a column (the default) or a row.
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }

    #[must_use]
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Disable every option.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keep the group label as the accessible name without drawing it (or
    /// the description).
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Called with the value of the option picked, by reference so
    /// `cx.listener` fits. Picking the selected option does not call it.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RadioList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let count = self.items.len();
        let rows: Vec<_> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let checked = self.value.as_ref() == Some(&item.value);
                let disabled = self.disabled || item.disabled;
                let id = ElementId::Name(format!("{}-{}", self.id, item.value).into());
                let focus = focus_handle(&id, window, cx);
                let show_focus = !disabled && is_focus_visible(&focus, window);
                let group = SharedString::from(format!("astryx-radio-{id}"));
                let on_change = self.on_change.clone();
                // Astryx's row is an `Item` carrying the radio's theme
                // props, so a theme's item rules (a selected row's
                // secondary text) reach it.
                let size = match self.size {
                    ControlSize::Sm => "sm",
                    ControlSize::Md => "md",
                };
                let mut props = vec![("density", "balanced"), ("align", "center"), ("size", size)];
                if checked {
                    props.push(("selected", "selected"));
                }
                if disabled {
                    props.push(("disabled", "disabled"));
                }
                let row_t = scoped_tokens(t, "item", &props, cx).unwrap_or(t);
                let value = item.value;
                gpui::base::Radio::new(id)
                    .group(group.clone())
                    .checked(checked)
                    .disabled(disabled)
                    .track_focus(&focus)
                    .accessibility_label(item.label.clone())
                    .set_position(i + 1, count)
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s2))
                    .when_some(on_change, |this, on_change| {
                        this.on_change(move |_, _, window, cx| on_change(&value, window, cx))
                    })
                    .child(indicator(
                        self.size, checked, disabled, show_focus, group, cx,
                    ))
                    // Astryx's `Item` content: the label in body type, the
                    // description in supporting type, faded together when
                    // disabled.
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .font_stack(cx.theme().body_font())
                            .font_weight(FontWeight(t.font.weight.normal))
                            .when(disabled, |this| this.opacity(0.5))
                            .child(
                                div()
                                    .type_style(&row_t.text.body)
                                    .text_color(row_t.color.text_primary.hsla())
                                    .child(item.label),
                            )
                            .when_some(item.description, |this, description| {
                                this.child(supporting(description, row_t, cx))
                            }),
                    )
                    // Astryx rings the row too, square, around the circle's
                    // own ring.
                    .when(show_focus, |this| {
                        this.child(focus_ring(t, t.focus.outline_color, 0.0, 0.0))
                    })
            })
            .collect();

        // Astryx's `Field` around a `radiogroup`.
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .when(!self.label_hidden, |this| {
                this.gap(px(t.space.s1)).child(
                    div()
                        .flex()
                        .flex_col()
                        .child(field_label(self.label.clone(), self.disabled, cx))
                        .when_some(self.description, |this, description| {
                            this.child(supporting(description, t, cx))
                        }),
                )
            })
            .child(
                gpui::base::RadioGroup::new(self.id)
                    .axis(self.orientation)
                    .flex()
                    .map(|this| match self.orientation {
                        Axis::Vertical => this.flex_col().gap(px(t.space.s2)),
                        Axis::Horizontal => this.flex_row().gap(px(t.space.s5)),
                    })
                    .children(rows),
            )
    }
}

/// Supporting text in the secondary color, as Astryx draws descriptions.
fn supporting(text: SharedString, t: &Tokens, cx: &App) -> Div {
    div()
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.supporting)
        .font_weight(FontWeight(t.font.weight.normal))
        .text_color(t.color.text_secondary.hsla())
        .child(text)
}

/// Astryx's `RadioIndicator`: a circle, filled with the accent and holding a
/// dot when checked.
fn indicator(
    size: ControlSize,
    checked: bool,
    disabled: bool,
    show_focus: bool,
    group: SharedString,
    cx: &App,
) -> Div {
    let t = cx.tokens();
    let c = &t.color;
    // Circle sizes from `RadioIndicator.tsx`. Its dot is a share of the
    // circle (8/20, 10/24) rounded to whole pixels, which at these sizes is
    // exactly 8 and 10.
    let (side, dot) = match size {
        ControlSize::Sm => (20.0, 8.0),
        ControlSize::Md => (24.0, 10.0),
    };
    let (fill, border, fill_hover, border_hover) = if checked {
        let hover = c.accent.mix(c.tint_hover, 0.15);
        (c.accent, c.accent, hover, hover)
    } else {
        (
            c.background_surface,
            c.border_emphasized,
            c.background_surface.mix(c.tint_hover, 0.05),
            c.border_emphasized.mix(c.tint_hover, 0.2),
        )
    };
    let (fill, border) = match (disabled, checked) {
        (true, true) => (fill, c.border),
        (true, false) => (c.background_muted, c.border),
        (false, _) => (fill, border),
    };
    let border_width = t.size.border_width;
    let radius = side / 2.0;

    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(px(radius))
        .border(px(border_width))
        .map(|this| {
            if disabled {
                // As for the checkbox: Astryx fades the whole circle, GPUI
                // fades each quad, so the border is painted already blended
                // over the fill, and the fill inside it.
                this.border_color(border.over(fill).hsla())
                    .opacity(0.5)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .rounded(px(radius - border_width))
                            .bg(fill.hsla()),
                    )
            } else {
                this.border_color(border.hsla())
                    .bg(fill.hsla())
                    .group_hover(group, move |s| {
                        s.bg(fill_hover.hsla()).border_color(border_hover.hsla())
                    })
            }
        })
        .when(checked, |this| {
            this.child(
                div()
                    .size(px(dot))
                    .rounded(px(dot / 2.0))
                    .bg(c.on_accent.hsla()),
            )
        })
        .when(show_focus, |this| {
            this.child(focus_ring(t, t.focus.outline_color, radius, border_width))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_list_builder() {
        let list = RadioList::new("contact", "Contact")
            .value("sms")
            .item(RadioListItem::new("email", "Email").description("Daily digest"))
            .items([RadioListItem::new("sms", "SMS").disabled(true)])
            .description("How we reach you")
            .orientation(Axis::Horizontal)
            .size(ControlSize::Sm)
            .disabled(true)
            .label_hidden(true)
            .on_change(|_, _, _| {});
        assert_eq!(list.value.as_deref(), Some("sms"));
        assert_eq!(list.items.len(), 2);
        assert_eq!(list.items[0].description.as_deref(), Some("Daily digest"));
        assert!(list.items[1].disabled);
        assert_eq!(list.description.as_deref(), Some("How we reach you"));
        assert_eq!(list.orientation, Axis::Horizontal);
        assert_eq!(list.size, ControlSize::Sm);
        assert!(list.disabled && list.label_hidden);
        assert!(list.on_change.is_some());
    }
}
