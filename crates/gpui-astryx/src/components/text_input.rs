use astryx_tokens::Component;
use std::rc::Rc;

use gpui::{
    App, ElementId, Focusable as _, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, RenderOnce, SharedString, Styled as _, Window,
    base::input::{Enter, Input, InputState},
    div,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    AstryxValue as _, astryx_values,
    field::{AttachedStatus, Field, Optionality},
    text_field::{
        ChangeHandler, EditorSlot, EngineConfig, EnterHandler, FieldFrame, Handlers, Sync,
        editor_style, shows_focus, status_icon,
    },
};
use crate::{
    AstryxStyled as _,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

astryx_values!(TextInputSize { Sm => "sm", Md => "md", Lg => "lg" });
astryx_values!(InputStatusType { Warning => "warning", Error => "error", Success => "success" });

/// The height of a [`TextInput`]: Astryx's element sizes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextInputSize {
    Sm,
    #[default]
    Md,
    Lg,
}

/// The kind of an [`InputStatus`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputStatusType {
    Warning,
    Error,
    Success,
}

/// A validation status for a field: a colored border and status icon, and
/// an optional message attached under the control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputStatus {
    status_type: InputStatusType,
    message: Option<SharedString>,
}

impl InputStatus {
    pub fn new(status_type: InputStatusType) -> Self {
        Self {
            status_type,
            message: None,
        }
    }

    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self::new(InputStatusType::Warning).message(message)
    }

    pub fn error(message: impl Into<SharedString>) -> Self {
        Self::new(InputStatusType::Error).message(message)
    }

    pub fn success(message: impl Into<SharedString>) -> Self {
        Self::new(InputStatusType::Success).message(message)
    }

    /// The text that says what is wrong (or right), shown under the control.
    #[must_use]
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn status_type(&self) -> InputStatusType {
        self.status_type
    }

    /// The message box attached under a control, if there is a message.
    pub(super) fn attached(self, overlap: f32) -> Option<AttachedStatus> {
        self.message.map(|message| AttachedStatus {
            status: self.status_type,
            message,
            overlap,
        })
    }
}

/// An Astryx text input: a label and an optional description above a
/// one-line text field, with an optional status under it.
///
/// Controlled: `on_change` reports the text after each edit; store it and
/// pass it back through [`TextInput::value`] on the next render. Editing,
/// selection, clipboard and IME come from `gpui-base`'s input engine.
#[derive(IntoElement)]
pub struct TextInput {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    value: SharedString,
    placeholder: SharedString,
    size: TextInputSize,
    disabled: bool,
    read_only: bool,
    masked: bool,
    optional: bool,
    required: bool,
    status: Option<InputStatus>,
    width: Option<Pixels>,
    on_change: Option<ChangeHandler>,
    on_enter: Option<EnterHandler>,
}

impl TextInput {
    /// A text input; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            value: SharedString::default(),
            placeholder: SharedString::default(),
            size: TextInputSize::default(),
            disabled: false,
            read_only: false,
            masked: false,
            optional: false,
            required: false,
            status: None,
            width: None,
            on_change: None,
            on_enter: None,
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

    #[must_use]
    pub fn size(mut self, size: TextInputSize) -> Self {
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

    /// Hide the text behind bullets, as Astryx's `type="password"`.
    #[must_use]
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`TextInput::required`].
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
    /// fits. Setting [`TextInput::value`] does not call it.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called when Enter is pressed in the field, unless it is disabled. A
    /// read-only field still calls it, as Astryx's `onEnter`.
    #[must_use]
    pub fn on_enter(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_enter = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TextInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let mut props = vec![("size", self.size.astryx_name())];
        if let Some(status) = &self.status {
            props.push(("status", status.status_type.astryx_name()));
        }
        if self.disabled {
            props.push(("disabled", "disabled"));
        }
        if self.read_only {
            props.push(("readonly", "readonly"));
        }
        let scoped = scoped_tokens(base, Component::TextInput, &props, cx);
        let t = scoped.unwrap_or(base);
        let icons = &cx.theme().astryx().icons;
        let themed = base.component(Component::TextInput, &props);

        let slot = window.use_keyed_state(self.id.clone(), cx, EditorSlot::<InputState>::new);
        let editor = slot.read(cx).editor.clone();
        let sync = Sync {
            config: EngineConfig {
                placeholder: self.placeholder.clone(),
                label: self.label.clone(),
                disabled: self.disabled,
                read_only: self.read_only,
                masked: self.masked,
                rows: 1,
            },
            style: editor_style(t),
            paddings: Default::default(),
            value: self.value.clone(),
            handlers: Handlers {
                change: self.on_change.clone(),
                enter: self.on_enter.clone().filter(|_| !self.disabled),
            },
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));

        let focus = editor.read(cx).focus_handle(cx);
        let disabled = self.disabled;
        let status = self.status.as_ref().map(InputStatus::status_type);
        let frame = FieldFrame::new(
            t,
            &themed,
            status,
            shows_focus(&focus, disabled, window),
            disabled,
        );
        let border_width = frame.border_width;
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let size = match self.size {
            TextInputSize::Sm => t.size.element_sm,
            TextInputSize::Md => t.size.element_md,
            TextInputSize::Lg => t.size.element_lg,
        };
        let height = size.max(t.text.body.line_height() + 2.0 * border_width);
        let group = SharedString::from(format!("astryx-text-input-{}", self.id));

        let control = div()
            .id(self.id.clone())
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .h(px(height))
            .pl(px(border_width + pad_start))
            .pr(px(border_width + pad_end))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_primary.hsla())
            .child(frame.render(t, group))
            .child(div().flex_1().min_w_0().child(Input::new(&editor)))
            // Icon size `md`, 1.25rem (`Icon/IconSize.stylex.ts`).
            .when_some(status, |this, status| {
                this.child(status_icon(status, t, icons, 20.0, disabled))
            })
            // The engine handles Enter only while the field is editable; a
            // read-only field's Enter reaches the frame instead.
            .when_some(
                self.on_enter
                    .clone()
                    .filter(|_| self.read_only && !disabled),
                |this, handler| this.on_action(move |_: &Enter, window, cx| handler(window, cx)),
            )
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
    fn text_input_builder() {
        let input = TextInput::new("name", "Name")
            .value("Ada")
            .placeholder("Your name")
            .description("As on your passport")
            .size(TextInputSize::Lg)
            .disabled(true)
            .read_only(true)
            .masked(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Too short"))
            .label_hidden(true)
            .width(px(320.0))
            .on_change(|_, _, _| {})
            .on_enter(|_, _| {});
        assert_eq!(input.value.as_ref(), "Ada");
        assert_eq!(input.placeholder.as_ref(), "Your name");
        assert_eq!(input.description.as_deref(), Some("As on your passport"));
        assert_eq!(input.size, TextInputSize::Lg);
        assert!(input.disabled && input.read_only && input.masked);
        assert!(input.optional && input.required && input.label_hidden);
        assert_eq!(
            input.status,
            Some(InputStatus::new(InputStatusType::Error).message("Too short"))
        );
        assert_eq!(input.width, Some(px(320.0)));
        assert!(input.on_change.is_some() && input.on_enter.is_some());
    }
}
