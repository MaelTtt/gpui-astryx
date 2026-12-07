use std::rc::Rc;

use astryx_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, RenderOnce, SharedString, Styled as _, Window,
    base::input::{Enter, Input, InputState},
    div,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    Button, ButtonVariant, ElementSize, Spinner, SpinnerSize, astryx_values,
    field::AttachedStatus,
    focus::hover_group,
    icon::{Glyph, icon},
    text_field::{
        EditorSlot, EnterHandler, FieldFrame, FieldProps, Sync, editor_style, field_setters,
        shows_focus, status_icon,
    },
};
use crate::{
    AstryxStyled as _,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

astryx_values!(InputStatusType { Warning => "warning", Error => "error", Success => "success" });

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
    field: FieldProps,
    masked: bool,
    on_enter: Option<EnterHandler>,
    start_icon: Option<AnyElement>,
    clear_button: bool,
    loading: bool,
}

impl TextInput {
    /// A text input; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            masked: false,
            on_enter: None,
            start_icon: None,
            clear_button: false,
            loading: false,
        }
    }

    /// An icon before the text, such as a search glass, drawn as given
    /// (Astryx's `startIcon`); Astryx draws its own icons 16 pixels wide in
    /// the theme's secondary icon color.
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self
    }

    /// Show a clear button while there is text, unless the field is
    /// disabled or read-only (Astryx's `hasClear`). It reports an empty
    /// value through `on_change` and returns focus to the field.
    #[must_use]
    pub fn clear_button(mut self, shown: bool) -> Self {
        self.clear_button = shown;
        self
    }

    /// Show a small spinner at the end of the field, for work in progress
    /// on its value (Astryx's `isLoading`).
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Hide the text behind bullets, as Astryx's `type="password"`.
    #[must_use]
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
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

field_setters!(TextInput);

impl RenderOnce for TextInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let f = &self.field;
        let props = f.theme_props();
        let scoped = scoped_tokens(base, Component::TextInput, &props, cx);
        let t = scoped.unwrap_or(base);
        let icons = &cx.theme().astryx().icons;
        let themed = base.component(Component::TextInput, &props);

        let slot = window.use_keyed_state(f.id.clone(), cx, EditorSlot::<InputState>::new);
        let editor = slot.read(cx).editor.clone();
        let sync = Sync {
            config: f.engine_config(self.masked, 1),
            style: editor_style(t),
            paddings: Default::default(),
            value: f.value.clone(),
            handlers: f.handlers(self.on_enter.clone().filter(|_| !f.disabled)),
            auto_focus: f.auto_focus,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));

        let focus = editor.read(cx).focus_handle(cx);
        let disabled = f.disabled;
        let status = f.status_type();
        let frame = FieldFrame::new(
            t,
            &themed,
            status,
            shows_focus(&focus, disabled, window),
            disabled,
        );
        let border_width = frame.border_width;
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let height = f
            .size
            .element(t)
            .max(t.text.body.line_height() + 2.0 * border_width);
        let group = hover_group("text-input", &f.id);
        let clear =
            (self.clear_button && !f.value.is_empty() && !disabled && !f.read_only).then(|| {
                let on_change = f.on_change.clone();
                let focus = focus.clone();
                // A ghost icon-only button, 20 pixels square, with a 16 pixel
                // cross (`Field/InputClearButton.tsx`). The tooltip names the
                // action; the accessible name says what it clears.
                Button::new(
                    ElementId::Name(format!("{}-clear", f.id).into()),
                    format!("Clear {}", f.label),
                )
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .icon_only(true)
                .tooltip("Clear")
                .height(20.0)
                .child(icon(
                    Glyph::Close.of(icons),
                    16.0,
                    t.color.icon_secondary.hsla(),
                ))
                .on_click(move |_, window, cx| {
                    if let Some(on_change) = &on_change {
                        on_change(&SharedString::default(), window, cx);
                    }
                    focus.focus(window, cx);
                })
            });
        let spinner = self.loading.then(|| {
            Spinner::new(ElementId::Name(format!("{}-spinner", f.id).into()))
                .size(SpinnerSize::Sm)
                .decorative()
        });

        let control = div()
            .id(f.id.clone())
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
            .when_some(self.start_icon, |this, start| {
                this.child(div().flex_none().flex().items_center().child(start))
            })
            .child(div().flex_1().min_w_0().child(Input::new(&editor)))
            // The spinner sits inward of the clear button, so the button
            // keeps its place when the field turns busy.
            .children(spinner)
            .children(clear)
            // Icon size `md`, 1.25rem (`Icon/IconSize.stylex.ts`).
            .when_some(status, |this, status| {
                this.child(status_icon(status, t, icons, 20.0, disabled))
            })
            // The engine handles Enter only while the field is editable; a
            // read-only field's Enter reaches the frame instead.
            .when_some(
                self.on_enter.clone().filter(|_| f.read_only && !disabled),
                |this, handler| this.on_action(move |_: &Enter, window, cx| handler(window, cx)),
            )
            .when(!disabled, |this| {
                // A press anywhere on the frame (padding, icons) focuses the
                // field, as Astryx's `useInputContainer`.
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                })
            });
        self.field.wrap(scope(scoped, control), t, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElementSize;

    #[test]
    fn text_input_builder() {
        let input = TextInput::new("name", "Name")
            .value("Ada")
            .placeholder("Your name")
            .description("As on your passport")
            .size(ElementSize::Lg)
            .disabled(true)
            .read_only(true)
            .masked(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Too short"))
            .label_hidden(true)
            .width(px(320.0))
            .on_change(|_, _, _| {})
            .on_enter(|_, _| {})
            .auto_focus(true)
            .on_focus(|_, _| {})
            .on_blur(|_, _| {})
            .start_icon(div())
            .clear_button(true)
            .loading(true);
        assert!(input.start_icon.is_some() && input.clear_button && input.loading);
        let f = &input.field;
        assert_eq!(f.value.as_ref(), "Ada");
        assert_eq!(f.placeholder.as_ref(), "Your name");
        assert_eq!(f.description.as_deref(), Some("As on your passport"));
        assert_eq!(f.size, ElementSize::Lg);
        assert!(f.disabled && f.read_only && input.masked);
        assert!(f.optional && f.required && f.label_hidden);
        assert_eq!(
            f.status,
            Some(InputStatus::new(InputStatusType::Error).message("Too short"))
        );
        assert_eq!(f.width, Some(px(320.0)));
        assert!(f.on_change.is_some() && input.on_enter.is_some());
        assert!(f.auto_focus && f.on_focus.is_some() && f.on_blur.is_some());
    }
}
