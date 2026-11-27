use std::{cell::RefCell, rc::Rc};

use astryx_tokens::Color;
use gpui::{
    App, AppContext as _, BoxShadow, ElementId, Entity, Focusable as _, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, RenderOnce,
    SharedString, Styled as _, Subscription, Window,
    base::input::{Enter, Input, InputAccessibility, InputEditorStyle, InputEvent, InputState},
    div, point,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    AstryxValue as _, astryx_values,
    field::{AttachedStatus, Field, Optionality},
    focus::is_focus_visible,
    icon::{Glyph, icon},
};
use crate::{
    AstryxStyled as _,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type EnterHandler = Rc<dyn Fn(&mut Window, &mut App)>;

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

/// The editing engine a [`TextInput`] keeps across frames.
struct EditorSlot {
    editor: Entity<InputState>,
    handlers: Rc<RefCell<Handlers>>,
    applied: Option<Applied>,
    _events: Subscription,
}

/// The current render's callbacks, which the engine's events reach.
#[derive(Default)]
struct Handlers {
    change: Option<ChangeHandler>,
    enter: Option<EnterHandler>,
}

/// What the slot last pushed into the engine, so it is pushed only on change.
#[derive(Clone, PartialEq)]
struct Applied {
    placeholder: SharedString,
    masked: bool,
    disabled: bool,
    read_only: bool,
    label: SharedString,
}

impl EditorSlot {
    fn new(window: &mut Window, cx: &mut gpui::Context<'_, Self>) -> Self {
        let editor = cx.new(|cx| InputState::new(window, cx));
        let handlers: Rc<RefCell<Handlers>> = Rc::default();
        let current = handlers.clone();
        let events = window.subscribe(&editor, cx, move |editor, event, window, cx| {
            // Cloned out first: a handler may re-render and swap them.
            match event {
                InputEvent::Change => {
                    let value = editor.read(cx).value();
                    let handler = current.borrow().change.clone();
                    if let Some(handler) = handler {
                        handler(&value, window, cx);
                    }
                }
                InputEvent::PressEnter { .. } => {
                    let handler = current.borrow().enter.clone();
                    if let Some(handler) = handler {
                        handler(window, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Blur => {}
            }
        });
        Self {
            editor,
            handlers,
            applied: None,
            _events: events,
        }
    }
}

/// The engine treats a fully transparent color as unset and falls back to its
/// own palette, so transparency is the smallest visible alpha instead.
fn ink(color: Color) -> Hsla {
    let mut color = color.hsla();
    if color.a == 0.0 {
        color.a = f32::MIN_POSITIVE;
    }
    color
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
        let scoped = scoped_tokens(base, "text-input", &props, cx);
        let t = scoped.unwrap_or(base);
        let c = &t.color;
        let icons = &cx.theme().astryx().icons;
        let themed = base.component("text-input", &props);

        let slot = window.use_keyed_state(self.id.clone(), cx, EditorSlot::new);
        let editor = slot.read(cx).editor.clone();
        let applied = Applied {
            placeholder: self.placeholder.clone(),
            masked: self.masked,
            disabled: self.disabled,
            read_only: self.read_only,
            label: self.label.clone(),
        };
        let style = InputEditorStyle {
            foreground: ink(c.text_primary),
            muted_foreground: ink(c.text_secondary),
            caret: ink(c.text_primary),
            selection: ink(c.accent_muted),
            background: ink(Color::rgba(0)),
            border: ink(Color::rgba(0)),
            ..Default::default()
        };
        let value = self.value.clone();
        slot.update(cx, |slot, cx| {
            *slot.handlers.borrow_mut() = Handlers {
                change: self.on_change.clone(),
                enter: self.on_enter.clone().filter(|_| !self.disabled),
            };
            let changed = slot.applied.as_ref() != Some(&applied);
            slot.editor.update(cx, |state, cx| {
                state.set_editor_style(style);
                if changed {
                    state.set_placeholder(applied.placeholder.clone(), window, cx);
                    state.set_masked(applied.masked, window, cx);
                    state.set_disabled(applied.disabled, cx);
                    state.set_readonly(applied.read_only, cx);
                    state.set_accessibility(
                        InputAccessibility::new(Some(if applied.masked {
                            gpui::Role::PasswordInput
                        } else {
                            gpui::Role::TextInput
                        }))
                        .with_label(Some(applied.label.clone()))
                        .with_placeholder(
                            (!applied.placeholder.is_empty()).then(|| applied.placeholder.clone()),
                        )
                        .with_value_exposed(!applied.masked),
                    );
                }
                // Controlled: show the caller's value. Typing reports the new
                // text first, so this only differs when the caller changed it
                // or refused the edit; `set_value` emits no change event.
                if state.value() != value {
                    state.set_value(value.clone(), window, cx);
                }
            });
            if changed {
                slot.applied = Some(applied);
            }
        });

        let focus = editor.read(cx).focus_handle(cx);
        let focused = focus.is_focused(window);
        // A disabled field keeps its tab stop; its ring shows only for
        // keyboard focus (`inputDisabledFocus.ts`).
        let show_focus = if self.disabled {
            is_focus_visible(&focus, window)
        } else {
            focused
        };
        let status = self.status.as_ref().map(InputStatus::status_type);
        let border_width = t.size.border_width;
        let border = status.map_or(
            if show_focus {
                c.accent
            } else {
                c.border_emphasized
            },
            |status| match status {
                InputStatusType::Warning => c.border_warning,
                InputStatusType::Error => c.border_error,
                InputStatusType::Success => c.border_success,
            },
        );
        // A theme's border color is unconditional in Astryx's theme layer,
        // which outranks the component's focus and status colors.
        let border = themed
            .color("border-color", c.text_primary)
            .unwrap_or(border);
        let corners = themed
            .edges("border-radius")
            .unwrap_or([t.radius.element; 4]);
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let size = match self.size {
            TextInputSize::Sm => t.size.element_sm,
            TextInputSize::Md => t.size.element_md,
            TextInputSize::Lg => t.size.element_lg,
        };
        let height = size.max(t.text.body.line_height() + 2.0 * border_width);
        let ring = |color: Color| BoxShadow {
            color: color.hsla(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(2.0),
            inset: true,
        };
        let focus_ring = show_focus.then(|| vec![ring(c.accent_muted)]);
        let hover_ring = match status {
            None => vec![ring(c.border_emphasized.with_alpha_factor(0.3))],
            Some(InputStatusType::Warning) => shadows(t.shadow.inset_warning),
            Some(InputStatusType::Error) => shadows(t.shadow.inset_error),
            Some(InputStatusType::Success) => shadows(t.shadow.inset_success),
        };
        let group = SharedString::from(format!("astryx-text-input-{}", self.id));
        let disabled = self.disabled;
        let [tl, tr, br, bl] = corners;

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
            .text_color(c.text_primary.hsla())
            // The frame is its own layer: the input engine already dims a
            // disabled field's text by half, as Astryx's opacity does, so
            // the opacity goes on the frame, its rings and the icons only.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_tl(px(tl))
                    .rounded_tr(px(tr))
                    .rounded_br(px(br))
                    .rounded_bl(px(bl))
                    .border(px(border_width))
                    .border_color(border.hsla())
                    .bg(c.background_surface.hsla())
                    .when(disabled, |this| this.opacity(0.5))
                    .child(super::padding_box(border_width, corners).map(
                        |this| match focus_ring {
                            Some(ring) => this.shadow(ring),
                            None if !disabled => {
                                this.group_hover(group, move |s| s.shadow(hover_ring))
                            }
                            None => this,
                        },
                    )),
            )
            .child(div().flex_1().min_w_0().child(Input::new(&editor)))
            .when_some(status, |this, status| {
                let (glyph, color) = match status {
                    InputStatusType::Warning => (Glyph::Warning, c.icon_warning),
                    InputStatusType::Error => (Glyph::Error, c.icon_error),
                    InputStatusType::Success => (Glyph::Success, c.icon_success),
                };
                // Icon size `md`, 1.25rem (`Icon/IconSize.stylex.ts`).
                this.child(
                    div()
                        .flex_none()
                        .when(disabled, |this| this.opacity(0.5))
                        .child(icon(glyph.of(icons), 20.0, color.hsla())),
                )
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
            status: self.status.and_then(|status| {
                status.message.map(|message| AttachedStatus {
                    status: status.status_type,
                    message,
                    overlap: size / 2.0,
                })
            }),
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
        assert!(input.on_change.is_some());
    }
}
