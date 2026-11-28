use std::rc::Rc;

use astryx_tokens::{Component, Property, TypeStyle};
use gpui::{
    App, Edges, ElementId, Focusable as _, Font, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, RenderOnce, SharedString, Styled as _,
    TextRun, Window,
    base::input::{IndentInline, OutdentInline, Textarea, TextareaState},
    div,
    prelude::FluentBuilder as _,
    px,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    AstryxValue as _, astryx_values,
    field::{Field, Optionality},
    icon::{Glyph, icon},
    text_field::{
        ChangeHandler, EditorSlot, EngineConfig, FieldFrame, Handlers, Sync, editor_style,
        shows_focus, status_icon,
    },
    text_input::InputStatus,
};
use crate::{
    AstryxStyled as _,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
};

astryx_values!(TextAreaSize { Sm => "sm", Md => "md", Lg => "lg" });

/// The inner padding of a [`TextArea`]; its height comes from its rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAreaSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// An Astryx text area: a label and an optional description above a
/// multi-line text field, with an optional status under it and an optional
/// character counter in it.
///
/// Controlled: `on_change` reports the text after each edit; store it and
/// pass it back through [`TextArea::value`] on the next render. Editing,
/// selection, clipboard and IME come from `gpui-base`'s input engine.
#[derive(IntoElement)]
pub struct TextArea {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    value: SharedString,
    placeholder: SharedString,
    rows: usize,
    max_length: Option<usize>,
    size: TextAreaSize,
    disabled: bool,
    read_only: bool,
    optional: bool,
    required: bool,
    status: Option<InputStatus>,
    width: Option<Pixels>,
    on_change: Option<ChangeHandler>,
}

impl TextArea {
    /// A text area; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            value: SharedString::default(),
            placeholder: SharedString::default(),
            rows: 3,
            max_length: None,
            size: TextAreaSize::default(),
            disabled: false,
            read_only: false,
            optional: false,
            required: false,
            status: None,
            width: None,
            on_change: None,
        }
    }

    /// The text in the field.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }

    /// Text shown while the field is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Supporting text between the label and the field.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The visible text rows, which set the field's height. Defaults to 3.
    #[must_use]
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Show a `count/limit` counter in the field, in user-perceived
    /// characters (an emoji counts as one). Past the limit the counter turns
    /// to the error color with a warning icon; the text is not cut, so
    /// validate in `on_change`.
    #[must_use]
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    #[must_use]
    pub fn size(mut self, size: TextAreaSize) -> Self {
        self.size = size;
        self
    }

    /// Dim the field and refuse edits.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Refuse edits but keep the full look, focus, selection and copy.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`TextArea::required`].
    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    /// Mark the label " ∙ Required".
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// The width of the whole field: label, control and status together.
    #[must_use]
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Keep the label as the accessible name without drawing it (or the
    /// description).
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Called with the text after each edit, by reference so `cx.listener`
    /// fits. Setting [`TextArea::value`] does not call it.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// gpui-base's `RIGHT_MARGIN`: the room its multi-line layout leaves after
/// the longest wrapped line.
const ENGINE_WRAP_MARGIN: f32 = 10.0;

/// Move focus as Tab and Shift-Tab do: through gpui-base's window root,
/// which keeps focus inside an open dialog, or straight on without one.
fn tab_away(forward: bool, window: &mut Window, cx: &mut App) {
    let name = if forward {
        "root::Tab"
    } else {
        "root::TabPrev"
    };
    match cx.build_action(name, None) {
        Ok(action) if window.root::<gpui::base::Root>().flatten().is_some() => {
            window.dispatch_action(action, cx);
        }
        _ if forward => window.focus_next(cx),
        _ => window.focus_prev(cx),
    }
}

/// The width `text` paints at. A GPUI text box rounds its width up to whole
/// pixels, which moves end-aligned text off the place Chrome draws it.
fn line_width(
    text: &SharedString,
    stack: &FontStack,
    style: &TypeStyle,
    weight: f32,
    window: &Window,
) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: Font {
            fallbacks: Some(stack.fallbacks.clone()),
            weight: FontWeight(weight),
            ..gpui::font(stack.family.clone())
        },
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(text.clone(), px(style.size), &[run], None)
        .width
}

/// A count in English digit groups, as Astryx's `{count, number}`.
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

impl RenderOnce for TextArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let mut props = vec![("size", self.size.astryx_name())];
        if let Some(status) = &self.status {
            props.push(("status", status.status_type().astryx_name()));
        }
        if self.disabled {
            props.push(("disabled", "disabled"));
        }
        if self.read_only {
            props.push(("readonly", "readonly"));
        }
        let scoped = scoped_tokens(base, Component::TextArea, &props, cx);
        let t = scoped.unwrap_or(base);
        let s = &t.space;
        let icons = &cx.theme().astryx().icons;
        let themed = base.component(Component::TextArea, &props);
        let status = self.status.as_ref().map(InputStatus::status_type);

        // The <textarea> carries its own padding, with room for the status
        // icon at its end and the counter under its text. A theme's inline
        // padding replaces the textarea's (Astryx's `derivedVarRegistry`:
        // `--_textarea-inline-padding`), which the overlays line up with.
        let pad_block = match self.size {
            TextAreaSize::Sm | TextAreaSize::Md => s.s1,
            TextAreaSize::Lg => s.s2,
        };
        let [pad_start, pad_inline] = themed.pair(Property::PaddingInline).unwrap_or([s.s2; 2]);
        let pad_end = pad_inline + if status.is_some() { s.s6 } else { 0.0 };
        let pad_bottom = if self.max_length.is_some() {
            s.s7
        } else {
            pad_block
        };
        let text_height = self.rows as f32 * t.text.body.line_height() + pad_block + pad_bottom;
        // The engine keeps a margin clear at the end of every wrapped line,
        // which a <textarea> does not: it comes out of the end padding, and
        // the engine's box reaches past a narrower padding.
        let engine_pad_end = (pad_end - ENGINE_WRAP_MARGIN).max(0.0);
        let overhang = (ENGINE_WRAP_MARGIN - pad_end).max(0.0);

        let slot = window.use_keyed_state(self.id.clone(), cx, EditorSlot::<TextareaState>::new);
        let editor = slot.read(cx).editor.clone();
        let sync = Sync {
            config: EngineConfig {
                placeholder: self.placeholder.clone(),
                label: self.label.clone(),
                disabled: self.disabled,
                read_only: self.read_only,
                masked: false,
                rows: self.rows,
            },
            style: editor_style(t),
            paddings: Edges {
                top: px(pad_block),
                right: px(engine_pad_end),
                bottom: px(pad_bottom),
                left: px(pad_start),
            },
            value: self.value.clone(),
            handlers: Handlers {
                change: self.on_change.clone(),
                enter: None,
            },
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));

        let focus = editor.read(cx).focus_handle(cx);
        let disabled = self.disabled;
        let frame = FieldFrame::new(
            t,
            &themed,
            status,
            shows_focus(&focus, disabled, window),
            disabled,
        );
        let border_width = frame.border_width;
        // Astryx zeroes the wrapper's own padding; a theme's other padding
        // on `text-area` still lands on it, around the <textarea>.
        let [wrap_top, wrap_end, wrap_bottom, wrap_start] =
            themed.edges(Property::Padding).unwrap_or_default();
        let [wrap_top, wrap_bottom] = themed
            .pair(Property::PaddingBlock)
            .unwrap_or([wrap_top, wrap_bottom]);
        let weight = t.font.weight.normal;
        let counter = self.max_length.map(|limit| {
            let count = self.value.graphemes(true).count();
            let label = SharedString::from(format!("{}/{}", grouped(count), grouped(limit)));
            let width = line_width(
                &label,
                cx.theme().body_font(),
                &t.text.supporting,
                weight,
                window,
            );
            (label, width, count > limit)
        });
        let size = match self.size {
            TextAreaSize::Sm => t.size.element_sm,
            TextAreaSize::Md => t.size.element_md,
            TextAreaSize::Lg => t.size.element_lg,
        };
        let group = SharedString::from(format!("astryx-text-area-{}", self.id));

        let control = div()
            .id(self.id.clone())
            .group(group.clone())
            .relative()
            .pt(px(border_width + wrap_top))
            .pb(px(border_width + wrap_bottom))
            .pl(px(border_width + wrap_start))
            .pr(px(border_width + wrap_end))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_primary.hsla())
            .child(frame.render(t, group))
            .child(
                div()
                    .h(px(text_height))
                    .mr(px(-overhang))
                    .child(Textarea::new(&editor)),
            )
            // Overlays sit in the wrapper's padding box, at the text's
            // inline inset; the status icon is size `md`, 1.25rem.
            .when_some(status, |this, status| {
                this.child(
                    div()
                        .absolute()
                        .top(px(border_width + s.s2))
                        .right(px(border_width + pad_inline))
                        .flex()
                        .items_center()
                        .child(status_icon(status, t, icons, 20.0, disabled)),
                )
            })
            .when_some(counter, |this, (label, width, over)| {
                let color = if over {
                    t.color.text_error
                } else {
                    t.color.text_secondary
                };
                this.child(
                    div()
                        .absolute()
                        .bottom(px(border_width + s.s1))
                        .right(px(border_width + pad_inline))
                        .flex()
                        .items_center()
                        .gap(px(s.s1))
                        .type_style(&t.text.supporting)
                        .font_weight(FontWeight(weight))
                        .text_color(color.hsla())
                        .when(disabled, |this| this.opacity(0.5))
                        // Icon size `sm`, 1rem, in the counter's color: a
                        // cue past the limit that is not color alone.
                        .when(over, |this| {
                            this.child(icon(Glyph::Warning.of(icons), 16.0, color.hsla()))
                        })
                        .child(div().w(width).whitespace_nowrap().child(label)),
                )
            })
            // A <textarea> leaves Tab to focus navigation, where the engine
            // would indent; the capture phase reaches it first.
            .capture_action(|_: &IndentInline, window, cx| {
                cx.stop_propagation();
                tab_away(true, window, cx);
            })
            .capture_action(|_: &OutdentInline, window, cx| {
                cx.stop_propagation();
                tab_away(false, window, cx);
            })
            .when(!disabled, |this| {
                // A press anywhere on the frame (padding, icons) focuses the
                // field, as Astryx's `useInputContainer`.
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                })
            });
        Field {
            description: self.description,
            label_hidden: self.label_hidden,
            disabled,
            optionality: Optionality::new(self.optional, self.required),
            status: self.status.and_then(|status| status.attached(size / 2.0)),
            ..Field::new(self.label)
        }
        .render(scope(scoped, control), cx)
        .when_some(self.width, |this, width| this.w(width))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_area_builder() {
        let area = TextArea::new("bio", "Bio")
            .value("Ada")
            .placeholder("About you")
            .description("Shown on your profile")
            .rows(5)
            .max_length(200)
            .size(TextAreaSize::Lg)
            .disabled(true)
            .read_only(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Too long"))
            .label_hidden(true)
            .width(px(320.0))
            .on_change(|_, _, _| {});
        assert_eq!(area.value.as_ref(), "Ada");
        assert_eq!(area.placeholder.as_ref(), "About you");
        assert_eq!(area.description.as_deref(), Some("Shown on your profile"));
        assert_eq!((area.rows, area.max_length), (5, Some(200)));
        assert_eq!(area.size, TextAreaSize::Lg);
        assert!(area.disabled && area.read_only);
        assert!(area.optional && area.required && area.label_hidden);
        assert_eq!(area.status, Some(InputStatus::error("Too long")));
        assert_eq!(area.width, Some(px(320.0)));
        assert!(area.on_change.is_some());
        assert_eq!(TextArea::new("a", "A").rows(0).rows, 1);
    }

    #[test]
    fn counter_groups_digits() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(2000), "2,000");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }
}
