//! What Astryx's text fields share: the editing engine a field keeps across
//! frames, and the bordered frame, focus ring and status icon drawn around it
//! (`Field/inputStyles.stylex.ts`).

use std::{cell::RefCell, rc::Rc};

use astryx_tokens::{Color, ComponentStyle, Icons, Property, Tokens};
use gpui::{
    App, AppContext as _, BoxShadow, Context, Div, Edges, Entity, EventEmitter, FocusHandle,
    Focusable, Hsla, InteractiveElement as _, ParentElement as _, Pixels, SharedString,
    Styled as _, Subscription, Window,
    base::input::{InputAccessibility, InputEditorStyle, InputEvent, InputState, TextareaState},
    div, point,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    focus::is_focus_visible,
    icon::{Glyph, icon},
    text_input::InputStatusType,
};
use crate::theme::{ColorExt as _, shadows};

pub(super) type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
pub(super) type EnterHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The engine settings that notify when set, so they are pushed only when
/// they change.
#[derive(Clone, PartialEq)]
pub(super) struct EngineConfig {
    pub(super) placeholder: SharedString,
    pub(super) label: SharedString,
    pub(super) disabled: bool,
    pub(super) read_only: bool,
    /// One-line fields only: hide the text behind bullets.
    pub(super) masked: bool,
    /// Multi-line fields only: the visible rows.
    pub(super) rows: usize,
}

/// The `gpui-base` editing states a field can keep.
pub(super) trait Engine: EventEmitter<InputEvent> + Focusable + Sized + 'static {
    fn create(window: &mut Window, cx: &mut Context<'_, Self>) -> Self;
    fn text(&self) -> SharedString;
    fn configure(&mut self, config: &EngineConfig, window: &mut Window, cx: &mut Context<'_, Self>);
    /// Settings that do not notify, so they can be set on every render.
    fn present(&mut self, style: InputEditorStyle, paddings: Edges<Pixels>);
    fn replace(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<'_, Self>);
}

fn accessibility(config: &EngineConfig, role: gpui::Role) -> InputAccessibility {
    InputAccessibility::new(Some(role))
        .with_label(Some(config.label.clone()))
        .with_placeholder((!config.placeholder.is_empty()).then(|| config.placeholder.clone()))
        .with_value_exposed(!config.masked)
}

impl Engine for InputState {
    fn create(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        Self::new(window, cx)
    }

    fn text(&self) -> SharedString {
        self.value()
    }

    fn configure(
        &mut self,
        config: &EngineConfig,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_placeholder(config.placeholder.clone(), window, cx);
        self.set_masked(config.masked, window, cx);
        self.set_disabled(config.disabled, cx);
        self.set_readonly(config.read_only, cx);
        self.set_accessibility(accessibility(
            config,
            if config.masked {
                gpui::Role::PasswordInput
            } else {
                gpui::Role::TextInput
            },
        ));
    }

    fn present(&mut self, style: InputEditorStyle, _: Edges<Pixels>) {
        self.set_editor_style(style);
    }

    fn replace(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.set_value(value, window, cx);
    }
}

impl Engine for TextareaState {
    fn create(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        Self::new(window, cx)
    }

    fn text(&self) -> SharedString {
        self.value()
    }

    fn configure(
        &mut self,
        config: &EngineConfig,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_placeholder(config.placeholder.clone(), window, cx);
        self.set_rows(config.rows, cx);
        self.set_disabled(config.disabled, cx);
        self.set_readonly(config.read_only, cx);
        self.set_accessibility(accessibility(config, gpui::Role::MultilineTextInput));
    }

    fn present(&mut self, style: InputEditorStyle, paddings: Edges<Pixels>) {
        self.set_editor_style(style);
        self.set_editor_paddings(paddings);
    }

    fn replace(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.set_value(value, window, cx);
    }
}

/// The editing engine a field keeps across frames, in keyed state.
pub(super) struct EditorSlot<E: Engine> {
    pub(super) editor: Entity<E>,
    handlers: Rc<RefCell<Handlers>>,
    applied: Option<EngineConfig>,
    _events: Subscription,
}

/// The current render's callbacks, which the engine's events reach.
#[derive(Default)]
pub(super) struct Handlers {
    pub(super) change: Option<ChangeHandler>,
    pub(super) enter: Option<EnterHandler>,
}

/// What one render asks of the engine.
pub(super) struct Sync {
    pub(super) config: EngineConfig,
    pub(super) style: InputEditorStyle,
    pub(super) paddings: Edges<Pixels>,
    pub(super) value: SharedString,
    pub(super) handlers: Handlers,
}

impl<E: Engine> EditorSlot<E> {
    pub(super) fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let editor = cx.new(|cx| E::create(window, cx));
        let handlers: Rc<RefCell<Handlers>> = Rc::default();
        let current = handlers.clone();
        let events = window.subscribe(&editor, cx, move |editor, event, window, cx| {
            // Cloned out first: a handler may re-render and swap them.
            match event {
                InputEvent::Change => {
                    let value = editor.read(cx).text();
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

    pub(super) fn sync(&mut self, sync: Sync, window: &mut Window, cx: &mut Context<'_, Self>) {
        *self.handlers.borrow_mut() = sync.handlers;
        let changed = self.applied.as_ref() != Some(&sync.config);
        let value = sync.value;
        self.editor.update(cx, |state, cx| {
            state.present(sync.style, sync.paddings);
            if changed {
                state.configure(&sync.config, window, cx);
            }
            // Controlled: show the caller's value. Typing reports the new
            // text first, so this only differs when the caller changed it
            // or refused the edit; replacing it emits no change event.
            if state.text() != value {
                state.replace(value, window, cx);
            }
        });
        if changed {
            self.applied = Some(sync.config);
        }
    }
}

/// The engine treats a fully transparent color as unset and falls back to its
/// own palette, so transparency is the smallest visible alpha instead.
pub(super) fn ink(color: Color) -> Hsla {
    let mut color = color.hsla();
    if color.a == 0.0 {
        color.a = f32::MIN_POSITIVE;
    }
    color
}

/// The engine colors of a field's text, from `t`.
pub(super) fn editor_style(t: &Tokens) -> InputEditorStyle {
    let c = &t.color;
    InputEditorStyle {
        foreground: ink(c.text_primary),
        muted_foreground: ink(c.text_secondary),
        caret: ink(c.text_primary),
        selection: ink(c.accent_muted),
        background: ink(Color::rgba(0)),
        border: ink(Color::rgba(0)),
        ..Default::default()
    }
}

/// Whether a field draws its focus look. A disabled field keeps its tab
/// stop; its ring shows only for keyboard focus (`inputDisabledFocus.ts`).
pub(super) fn shows_focus(focus: &FocusHandle, disabled: bool, window: &Window) -> bool {
    if disabled {
        is_focus_visible(focus, window)
    } else {
        focus.is_focused(window)
    }
}

/// The border box Astryx's input wrapper draws, with a theme's overrides.
pub(super) struct FieldFrame {
    pub(super) border_width: f32,
    pub(super) corners: [f32; 4],
    border: Color,
    ring: Option<Vec<BoxShadow>>,
    hover_ring: Vec<BoxShadow>,
    disabled: bool,
}

impl FieldFrame {
    pub(super) fn new(
        t: &Tokens,
        themed: &ComponentStyle<'_>,
        status: Option<InputStatusType>,
        focused: bool,
        disabled: bool,
    ) -> Self {
        let c = &t.color;
        let border = status.map_or(
            if focused {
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
        let ring = |color: Color| BoxShadow {
            color: color.hsla(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(2.0),
            inset: true,
        };
        Self {
            border_width: t.size.border_width,
            corners: themed
                .edges(Property::BorderRadius)
                .unwrap_or([t.radius.element; 4]),
            // A theme's border color is unconditional in Astryx's theme
            // layer, which outranks the component's focus and status colors.
            border: themed
                .color(Property::BorderColor, c.text_primary)
                .unwrap_or(border),
            ring: focused.then(|| vec![ring(c.accent_muted)]),
            hover_ring: match status {
                None => vec![ring(c.border_emphasized.with_alpha_factor(0.3))],
                Some(InputStatusType::Warning) => shadows(t.shadow.inset_warning),
                Some(InputStatusType::Error) => shadows(t.shadow.inset_error),
                Some(InputStatusType::Success) => shadows(t.shadow.inset_success),
            },
            disabled,
        }
    }

    /// The frame, filling the field it is an absolute child of; `group` is
    /// the field's hover group. The frame is its own layer: the input engine
    /// already dims a disabled field's text by half, as Astryx's opacity
    /// does, so the opacity goes on the frame, its rings and the icons only.
    pub(super) fn render(self, t: &Tokens, group: SharedString) -> Div {
        let [tl, tr, br, bl] = self.corners;
        let disabled = self.disabled;
        let hover_ring = self.hover_ring;
        div()
            .absolute()
            .inset_0()
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .border(px(self.border_width))
            .border_color(self.border.hsla())
            .bg(t.color.background_surface.hsla())
            .when(disabled, |this| this.opacity(0.5))
            .child(super::padding_box(self.border_width, self.corners).map(
                |this| match self.ring {
                    Some(ring) => this.shadow(ring),
                    None if !disabled => this.group_hover(group, move |s| s.shadow(hover_ring)),
                    None => this,
                },
            ))
    }
}

/// A status's glyph in its icon color, at `size`.
pub(super) fn status_icon(
    status: InputStatusType,
    t: &Tokens,
    icons: &'static Icons,
    size: f32,
    disabled: bool,
) -> Div {
    let c = &t.color;
    let (glyph, color) = match status {
        InputStatusType::Warning => (Glyph::Warning, c.icon_warning),
        InputStatusType::Error => (Glyph::Error, c.icon_error),
        InputStatusType::Success => (Glyph::Success, c.icon_success),
    };
    div()
        .flex_none()
        .when(disabled, |this| this.opacity(0.5))
        .child(icon(glyph.of(icons), size, color.hsla()))
}
