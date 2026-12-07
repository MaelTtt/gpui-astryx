//! Astryx's `Selector` and `SelectorOption`: a labeled dropdown field for
//! choosing one option from a list, with optional sections, dividers, search
//! and a clear button.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use astryx_tokens::{Color, Component, ComponentStyle, Property, Tokens};
use gpui::{
    AnyElement, App, ElementId, FocusHandle, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, KeyBinding, KeyDownEvent, MouseButton, ParentElement as _, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    base::{
        actions::{Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectUp},
        input::{Input, InputState},
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    AstryxValue as _, Divider, ElementSize, InputStatus, PopoverAlignment, PopoverPlacement,
    Spinner, SpinnerSize, ThemedBox, Tooltip, astryx_values, drop_shadows,
    field::{CLEAR_BUTTON_HEIGHT, Field, FieldStatusVariant, Optionality, clear_button},
    focus::{ControlFocus, hover_group, is_focus_visible},
    icon::{Glyph, current_color_icon, icon},
    padding_box,
    popover::{anchor, place, toward},
    text_field::{
        EditorSlot, EngineConfig, FieldFrame, Handlers, Sync, TextEntryTraits, editor_style,
        shows_focus, status_icon,
    },
    themed_padding_block, themed_padding_inline,
    tooltip::entrance,
    truncate::truncated_line,
};
use crate::{
    AstryxStyled as _, fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The listbox's height cap (`maxHeight: min(300px, …)` in `Selector.tsx`).
const MAX_HEIGHT: f32 = 300.0;
/// Minimum trigger line box, matching `max(..., 20px, 1rem)` in `Selector.tsx`.
const MIN_TRIGGER_LINE_HEIGHT: f32 = 20.0;
/// How long typed characters build one typeahead search.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(500);

/// Key context for an open listbox without a search field.
const LISTBOX_CONTEXT: &str = "SelectorListbox";
/// Key context for an open listbox with a search field (Home/End stay with the caret).
const SEARCH_CONTEXT: &str = "SelectorSearch";

/// Registers Selector's keyboard navigation bindings.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("tab", Cancel, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("shift-tab", Cancel, Some(LISTBOX_CONTEXT)),
        KeyBinding::new("up", SelectUp, Some(SEARCH_CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(SEARCH_CONTEXT)),
        KeyBinding::new("pageup", SelectFirst, Some(SEARCH_CONTEXT)),
        KeyBinding::new("pagedown", SelectLast, Some(SEARCH_CONTEXT)),
        KeyBinding::new("tab", Cancel, Some(SEARCH_CONTEXT)),
        KeyBinding::new("shift-tab", Cancel, Some(SEARCH_CONTEXT)),
    ]);
}

/// Visual treatment of a [`Selector`]'s trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectorVariant {
    /// Bordered form field trigger.
    #[default]
    Input,
    /// Borderless neutral-filled trigger matching secondary buttons.
    Secondary,
    /// Borderless transparent trigger matching ghost buttons.
    Ghost,
}

astryx_values!(SelectorVariant {
    Input => "input",
    Secondary => "secondary",
    Ghost => "ghost",
});

/// Which edge of a [`Selector`] option row shows the selection checkmark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectorIndicatorPosition {
    Start,
    #[default]
    End,
}

astryx_values!(SelectorIndicatorPosition {
    Start => "start",
    End => "end",
});

/// How a [`SelectorOption`]'s label and description sit together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectorOptionLayout {
    /// Description on its own line below the label.
    #[default]
    Stacked,
    /// Label and description on one line.
    Inline,
}

astryx_values!(SelectorOptionLayout {
    Stacked => "stacked",
    Inline => "inline",
});

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ClearHandler = Rc<dyn Fn(&(), &mut Window, &mut App)>;
type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// One selectable option in a [`Selector`].
pub struct SelectorOption {
    value: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    disabled: bool,
    icon: Option<AnyElement>,
    glyph: Option<Glyph>,
    end_content: Option<AnyElement>,
    layout: SelectorOptionLayout,
}

impl SelectorOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            disabled: false,
            icon: None,
            glyph: None,
            end_content: None,
            layout: SelectorOptionLayout::default(),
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

    /// Drawn before the label in a 1rem box, in the secondary icon color;
    /// the trigger shows the selected option's icon. While the list is
    /// open the option's row draws the element, so the trigger shows none.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self.glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.glyph = Glyph::by_name(name);
        self.icon = None;
        self
    }

    /// The option's icon, which leaves it: an element, or a named glyph in
    /// the current text color.
    fn take_icon(&mut self, icons: &'static astryx_tokens::Icons, rem: f32) -> Option<AnyElement> {
        self.icon.take().or_else(|| {
            self.glyph
                .take()
                .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
        })
    }

    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn layout(mut self, layout: SelectorOptionLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn value(&self) -> &SharedString {
        &self.value
    }

    pub fn label(&self) -> &SharedString {
        &self.label
    }
}

impl gpui::prelude::FluentBuilder for SelectorOption {}

impl From<&str> for SelectorOption {
    fn from(value: &str) -> Self {
        Self::new(value.to_string(), value.to_string())
    }
}

impl From<String> for SelectorOption {
    fn from(value: String) -> Self {
        Self::new(value.clone(), value)
    }
}

impl From<SharedString> for SelectorOption {
    fn from(value: SharedString) -> Self {
        Self::new(value.clone(), value)
    }
}

/// A titled section of options in a [`Selector`].
#[derive(Default)]
pub struct SelectorSection {
    title: Option<SharedString>,
    options: Vec<SelectorOption>,
}

impl SelectorSection {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into()).filter(|t: &SharedString| !t.is_empty());
        self
    }

    #[must_use]
    pub fn option(mut self, option: impl Into<SelectorOption>) -> Self {
        self.options.push(option.into());
        self
    }

    #[must_use]
    pub fn options<O: Into<SelectorOption>>(
        mut self,
        options: impl IntoIterator<Item = O>,
    ) -> Self {
        self.options.extend(options.into_iter().map(Into::into));
        self
    }
}

impl gpui::prelude::FluentBuilder for SelectorSection {}

/// A divider rule between [`Selector`] options.
#[derive(Clone, Copy, Debug, Default)]
pub struct SelectorDivider;

impl SelectorDivider {
    pub fn new() -> Self {
        Self
    }
}

/// Anything a [`Selector`]'s option list holds: an option, a section, or a divider.
pub enum SelectorEntry {
    Option(SelectorOption),
    Section(SelectorSection),
    Divider,
}

impl From<SelectorOption> for SelectorEntry {
    fn from(option: SelectorOption) -> Self {
        Self::Option(option)
    }
}

impl From<SelectorSection> for SelectorEntry {
    fn from(section: SelectorSection) -> Self {
        Self::Section(section)
    }
}

impl From<SelectorDivider> for SelectorEntry {
    fn from(_: SelectorDivider) -> Self {
        Self::Divider
    }
}

impl From<&str> for SelectorEntry {
    fn from(value: &str) -> Self {
        Self::Option(SelectorOption::from(value))
    }
}

impl From<String> for SelectorEntry {
    fn from(value: String) -> Self {
        Self::Option(SelectorOption::from(value))
    }
}

impl From<SharedString> for SelectorEntry {
    fn from(value: SharedString) -> Self {
        Self::Option(SelectorOption::from(value))
    }
}

/// Astryx's `Selector`: a labeled dropdown field for picking one option from
/// a list.
///
/// Controlled: pass the current value with [`value`](Self::value) and listen
/// for picks with [`on_change`](Self::on_change). Clicking the trigger, or
/// pressing Enter, Space, Down or Up on it, opens the option list; arrow keys,
/// Home, End and typeahead (or live search with [`has_search`](Self::has_search))
/// move through options, and Escape, Tab or a click outside closes it and
/// returns focus to the trigger.
///
/// ```no_run
/// # use gpui_astryx::*;
/// Selector::new("fruit", "Fruit")
///     .value("Apple")
///     .options(["Apple", "Banana", "Orange"])
///     .on_change(|value, _, _| println!("picked {value}"));
/// ```
#[derive(IntoElement)]
pub struct Selector {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    label_tooltip: Option<SharedString>,
    optional: bool,
    required: bool,
    disabled: bool,
    read_only: bool,
    loading: bool,
    entries: Vec<SelectorEntry>,
    value: Option<SharedString>,
    on_change: Option<SelectHandler>,
    has_clear: bool,
    on_clear: Option<ClearHandler>,
    placeholder: Option<SharedString>,
    size: ElementSize,
    variant: SelectorVariant,
    status: Option<InputStatus>,
    status_variant: Option<FieldStatusVariant>,
    width: Option<Pixels>,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    disabled_message: Option<SharedString>,
    indicator_position: SelectorIndicatorPosition,
    has_search: bool,
    search_placeholder: Option<SharedString>,
    empty_text: Option<SharedString>,
    empty_search_text: Option<SharedString>,
    placement: Option<PopoverPlacement>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChangeHandler>,
}

impl Selector {
    /// A selector; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            label_tooltip: None,
            optional: false,
            required: false,
            disabled: false,
            read_only: false,
            loading: false,
            entries: Vec::new(),
            value: None,
            on_change: None,
            has_clear: false,
            on_clear: None,
            placeholder: None,
            size: ElementSize::default(),
            variant: SelectorVariant::default(),
            status: None,
            status_variant: None,
            width: None,
            start_icon: None,
            start_glyph: None,
            disabled_message: None,
            indicator_position: SelectorIndicatorPosition::default(),
            has_search: false,
            search_placeholder: None,
            empty_text: None,
            empty_search_text: None,
            placement: None,
            open: None,
            default_open: false,
            on_open_change: None,
        }
    }

    #[must_use]
    pub fn option(mut self, entry: impl Into<SelectorEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    #[must_use]
    pub fn options<E: Into<SelectorEntry>>(mut self, entries: impl IntoIterator<Item = E>) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// The currently selected option's value. Omit for the placeholder.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Called with the chosen option's value, by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Show a clear (×) button while a value is selected.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Called when the user clears the selection (via the clear button or
    /// Delete/Backspace on the closed trigger).
    #[must_use]
    pub fn on_clear(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: SelectorVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Help for an [`InfoTip`](crate::InfoTip) after the label, named
    /// "About {label}" (`labelTooltip`).
    #[must_use]
    pub fn label_tooltip(mut self, help: impl Into<SharedString>) -> Self {
        self.label_tooltip = Some(help.into());
        self
    }

    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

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

    /// How the status message sits below the control. Defaults to
    /// [`FieldStatusVariant::Attached`] for [`SelectorVariant::Input`] and
    /// [`FieldStatusVariant::Detached`] for `Secondary` and `Ghost`.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = Some(variant);
        self
    }

    #[must_use]
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Drawn at the trigger's start in the secondary icon color, in place
    /// of the selected option's icon.
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self.start_glyph = None;
        self
    }

    /// Why a disabled selector is disabled, shown in a tooltip above the
    /// trigger while the pointer is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn start_icon_named(mut self, name: &str) -> Self {
        self.start_glyph = Glyph::by_name(name);
        self.start_icon = None;
        self
    }

    #[must_use]
    pub fn indicator_position(mut self, position: SelectorIndicatorPosition) -> Self {
        self.indicator_position = position;
        self
    }

    /// Show a search input at the top of the option list to filter options.
    #[must_use]
    pub fn has_search(mut self, has_search: bool) -> Self {
        self.has_search = has_search;
        self
    }

    #[must_use]
    pub fn search_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    #[must_use]
    pub fn empty_search_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_search_text = Some(text.into());
        self
    }

    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = Some(placement);
        self
    }

    /// Control the popup's open state; report requests with
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Start with the popup open on first mount (uncontrolled).
    #[must_use]
    pub fn default_open(mut self, default_open: bool) -> Self {
        self.default_open = default_open;
        self
    }

    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenMode {
    Pointer,
    KeyboardFirst,
    KeyboardLast,
}

#[derive(Default)]
struct SelectorState {
    shown: Cell<bool>,
    open_mode: Cell<Option<OpenMode>>,
    highlighted: Cell<Option<usize>>,
    keyboard_highlight: Cell<bool>,
    query: RefCell<SharedString>,
    typed: RefCell<(String, Option<Instant>)>,
    was_open: Cell<bool>,
    opener: RefCell<Option<FocusHandle>>,
    inside: Cell<bool>,
}

#[derive(Clone)]
struct FlatOption {
    value: SharedString,
    label: SharedString,
    label_lower: String,
    disabled: bool,
}

fn flatten_options(entries: &[SelectorEntry]) -> Vec<FlatOption> {
    let mut out = Vec::new();
    for entry in entries {
        match entry {
            SelectorEntry::Option(opt) => out.push(FlatOption {
                value: opt.value.clone(),
                label: opt.label.clone(),
                label_lower: opt.label.to_lowercase(),
                disabled: opt.disabled,
            }),
            SelectorEntry::Section(section) => {
                for opt in &section.options {
                    out.push(FlatOption {
                        value: opt.value.clone(),
                        label: opt.label.clone(),
                        label_lower: opt.label.to_lowercase(),
                        disabled: opt.disabled,
                    });
                }
            }
            SelectorEntry::Divider => {}
        }
    }
    out
}

fn matches_query(label_lower: &str, query_lower: &str) -> bool {
    query_lower.is_empty() || label_lower.contains(query_lower)
}

fn find_opening_index(
    items: &[FlatOption],
    value: Option<&SharedString>,
    from_end: bool,
) -> Option<usize> {
    if let Some(value) = value
        && let Some(idx) = items
            .iter()
            .position(|item| &item.value == value && !item.disabled)
    {
        return Some(idx);
    }
    if from_end {
        items.iter().rposition(|item| !item.disabled)
    } else {
        items.iter().position(|item| !item.disabled)
    }
}

fn step_highlight(items: &[FlatOption], current: Option<usize>, motion: Motion) -> Option<usize> {
    let enabled: Vec<usize> = items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| (!item.disabled).then_some(i))
        .collect();
    if enabled.is_empty() {
        return None;
    }
    match motion {
        Motion::Next => {
            let pos = current
                .and_then(|c| enabled.iter().position(|&i| i == c))
                .map_or(0, |p| (p + 1).min(enabled.len() - 1));
            Some(enabled[pos])
        }
        Motion::Previous => {
            let pos = current
                .and_then(|c| enabled.iter().position(|&i| i == c))
                .map_or(enabled.len() - 1, |p| p.saturating_sub(1));
            Some(enabled[pos])
        }
        Motion::First => enabled.first().copied(),
        Motion::Last => enabled.last().copied(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Next,
    Previous,
    First,
    Last,
}

fn typeahead_match(
    items: &[FlatOption],
    current: Option<usize>,
    state: &SelectorState,
    typed: &str,
) -> Option<usize> {
    let now = Instant::now();
    let mut search = state.typed.borrow_mut();
    if search
        .1
        .is_none_or(|at| now.duration_since(at) > TYPEAHEAD_RESET)
    {
        search.0.clear();
    }
    search.0.push_str(&typed.to_lowercase());
    search.1 = Some(now);
    let query = search.0.as_str();
    let mut chars = query.chars();
    let first = chars.next()?;
    let repeated = chars.all(|c| c == first);
    let count = items.len();
    if count == 0 {
        return None;
    }
    let start = current.map_or(0, |i| if repeated { i + 1 } else { i });
    (0..count)
        .map(|offset| (start + offset) % count)
        .find(|&i| {
            !items[i].disabled
                && (items[i].label_lower.starts_with(query)
                    || (repeated && items[i].label_lower.starts_with(first)))
        })
}

fn printable_char(event: &KeyDownEvent) -> Option<&str> {
    let ks = &event.keystroke;
    let m = &ks.modifiers;
    if m.control || m.alt || m.platform || m.function {
        return None;
    }
    ks.key_char
        .as_deref()
        .or(Some(ks.key.as_str()))
        .filter(|typed| typed.chars().count() == 1 && !typed.trim().is_empty())
}

/// Computes the trigger's line height and block padding, matching `Selector.tsx`.
fn trigger_metrics(
    variant: SelectorVariant,
    size: ElementSize,
    t: &Tokens,
    themed: &ComponentStyle<'_>,
    rem: f32,
) -> (f32, f32, [f32; 2]) {
    let size_el = size.element(t);
    let bw = t.size.border_width;
    let line_height = match variant {
        SelectorVariant::Input => t
            .space
            .s5
            .min((size_el - 2.0 * bw).max(1.5 * t.text.label.size))
            .max(MIN_TRIGGER_LINE_HEIGHT)
            .max(rem),
        SelectorVariant::Secondary | SelectorVariant::Ghost => {
            t.space.s5.max(MIN_TRIGGER_LINE_HEIGHT).max(rem)
        }
    };
    let default_block = ((size_el - line_height - 2.0 * bw) / 2.0).max(0.0);
    let pad_block = themed_padding_block(themed).unwrap_or([default_block; 2]);
    (size_el, line_height, pad_block)
}

impl RenderOnce for Selector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let named = |name: &str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let disabled = self.disabled;
        let read_only = self.read_only && !disabled;
        let can_open = !disabled && !read_only;

        let default_open = self.default_open && can_open;
        let internal = window.use_keyed_state(named("open"), cx, move |_, _| default_open);
        let open = if can_open {
            self.open.unwrap_or(*internal.read(cx))
        } else {
            false
        };
        let state = window
            .use_keyed_state(named("state"), cx, |_, _| Rc::new(SelectorState::default()))
            .read(cx)
            .clone();

        let was_open = state.was_open.replace(open);
        if open && !was_open {
            *state.opener.borrow_mut() = window.focused(cx);
        } else if !open && was_open {
            *state.query.borrow_mut() = SharedString::default();
            state.typed.borrow_mut().0.clear();
            state.highlighted.set(None);
            state.keyboard_highlight.set(false);
            let opener = state.opener.borrow_mut().take();
            let inside = state.inside.replace(false) || window.focused(cx).is_none();
            if let Some(opener) = opener.filter(|_| inside) {
                window.defer(cx, move |window, cx| window.focus(&opener, cx));
            }
        }

        let user_open = self.on_open_change;
        let request: OpenChangeHandler = Rc::new(move |next: &bool, window, cx| {
            let next = *next && can_open;
            internal.update(cx, |open, _| *open = next);
            if let Some(user) = &user_open {
                user(&next, window, cx);
            }
            window.refresh();
        });

        let base = cx.tokens();
        let status_type = self.status.as_ref().map(InputStatus::status_type);
        let effective_status_variant = match (self.variant, self.status_variant) {
            (SelectorVariant::Input, Some(v)) => v,
            (SelectorVariant::Input, None) => FieldStatusVariant::Attached,
            (_, Some(FieldStatusVariant::Attached) | None) => FieldStatusVariant::Detached,
            (_, Some(v)) => v,
        };
        let mut theme_props = vec![
            ("variant", self.variant.astryx_name()),
            ("size", self.size.astryx_name()),
        ];
        if let Some(status) = status_type {
            theme_props.push(("status", status.astryx_name()));
        }
        if disabled {
            theme_props.push(("disabled", "disabled"));
        }
        if read_only {
            theme_props.push(("readonly", "readonly"));
        }
        let scoped = scoped_tokens(base, Component::Selector, &theme_props, cx);
        let t = scoped.unwrap_or(base);
        let themed = base.component(Component::Selector, &theme_props);
        let icons = &cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());

        let flat = Rc::new(flatten_options(&self.entries));
        let selected_index = self
            .value
            .as_ref()
            .and_then(|val| flat.iter().position(|item| &item.value == val));
        let selected_label = selected_index.map(|i| flat[i].label.clone());
        let has_value = selected_label.is_some();
        let placeholder = self
            .placeholder
            .unwrap_or_else(|| translate(cx, "@astryx.selector.placeholder", &[]));
        let display_text = selected_label.unwrap_or(placeholder);

        let trigger_focus = ControlFocus::new(&named("trigger"), false, window, cx);
        let trigger_handle = trigger_focus.handle.clone();
        let group = hover_group("selector", &id);
        let [pad_start, pad_end] = themed_padding_inline(&themed).unwrap_or([t.space.s3; 2]);
        let (min_h, line_height, [pad_top, pad_bottom]) =
            trigger_metrics(self.variant, self.size, t, &themed, rem);

        let show_status_icon =
            status_type.is_some() && effective_status_variant != FieldStatusVariant::Detached;
        let show_clear = self.has_clear && has_value && !disabled && !read_only;

        // Icon from selected option when closed and no explicit start_icon.
        let mut entries = self.entries;
        let start_icon = self.start_icon.or_else(|| {
            self.start_glyph
                .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
        });
        // The trigger shows the selected option's icon, open or closed. An
        // element can be drawn once, so while the list shows it too, only a
        // named glyph reaches the trigger.
        let trigger_icon = |opt: &mut SelectorOption| {
            if open {
                opt.glyph
                    .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
            } else {
                opt.take_icon(icons, rem)
            }
        };
        let selected_icon = if start_icon.is_none() {
            self.value.as_ref().and_then(|val| {
                for entry in &mut entries {
                    match entry {
                        SelectorEntry::Option(opt) if &opt.value == val => {
                            return trigger_icon(opt);
                        }
                        SelectorEntry::Section(sec) => {
                            for opt in &mut sec.options {
                                if &opt.value == val {
                                    return trigger_icon(opt);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                None
            })
        } else {
            None
        };
        let leading_icon = start_icon.or(selected_icon);

        let on_change = self.on_change;
        let on_clear = self.on_clear;
        let has_clear = self.has_clear;
        let has_search = self.has_search;
        let current_value = self.value.clone();

        // Trigger keyboard handling: closed opens/clears/typeaheads, and open
        // without search keeps focus on the trigger (Astryx's combobox model).
        let trigger_keys = {
            let (state, request, flat, on_change, on_clear, current_value) = (
                state.clone(),
                request.clone(),
                flat.clone(),
                on_change.clone(),
                on_clear.clone(),
                current_value.clone(),
            );
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if !can_open {
                    return;
                }
                let ks = &event.keystroke;
                if ks.key.as_str() == "escape" && open {
                    request(&false, window, cx);
                    cx.stop_propagation();
                    return;
                }
                if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                    return;
                }
                if open && !has_search {
                    match ks.key.as_str() {
                        "down" => {
                            let next = step_highlight(&flat, state.highlighted.get(), Motion::Next);
                            state.highlighted.set(next);
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "up" => {
                            let next =
                                step_highlight(&flat, state.highlighted.get(), Motion::Previous);
                            state.highlighted.set(next);
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "home" | "pageup" => {
                            let next =
                                step_highlight(&flat, state.highlighted.get(), Motion::First);
                            state.highlighted.set(next);
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "end" | "pagedown" => {
                            let next = step_highlight(&flat, state.highlighted.get(), Motion::Last);
                            state.highlighted.set(next);
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "enter" | "space" => {
                            if let Some(idx) = state.highlighted.get()
                                && let Some(item) = flat.get(idx)
                                && !item.disabled
                                && let Some(on_change) = &on_change
                            {
                                on_change(&item.value, window, cx);
                            }
                            request(&false, window, cx);
                            cx.stop_propagation();
                        }
                        "tab" => {
                            request(&false, window, cx);
                        }
                        _ => {
                            if let Some(ch) = printable_char(event)
                                && let Some(idx) =
                                    typeahead_match(&flat, state.highlighted.get(), &state, ch)
                            {
                                state.highlighted.set(Some(idx));
                                state.keyboard_highlight.set(true);
                                window.refresh();
                                cx.stop_propagation();
                            }
                        }
                    }
                    return;
                }
                if open {
                    return;
                }
                match ks.key.as_str() {
                    "down" => {
                        state.open_mode.set(Some(OpenMode::KeyboardFirst));
                        request(&true, window, cx);
                        cx.stop_propagation();
                    }
                    "up" => {
                        state.open_mode.set(Some(OpenMode::KeyboardLast));
                        request(&true, window, cx);
                        cx.stop_propagation();
                    }
                    "backspace" | "delete" if has_clear && current_value.is_some() => {
                        state.typed.borrow_mut().0.clear();
                        if let Some(on_clear) = &on_clear {
                            on_clear(&(), window, cx);
                        }
                        cx.stop_propagation();
                    }
                    _ => {
                        if let Some(ch) = printable_char(event) {
                            if has_search {
                                let mut q = state.query.borrow_mut();
                                let mut next = q.to_string();
                                next.push_str(ch);
                                *q = next.into();
                                drop(q);
                                state.open_mode.set(Some(OpenMode::KeyboardFirst));
                                request(&true, window, cx);
                                cx.stop_propagation();
                            } else if let Some(idx) =
                                typeahead_match(&flat, selected_index, &state, ch)
                            {
                                let next = &flat[idx].value;
                                if current_value.as_ref() != Some(next)
                                    && let Some(on_change) = &on_change
                                {
                                    on_change(next, window, cx);
                                }
                                cx.stop_propagation();
                            }
                        }
                    }
                }
            }
        };

        let trigger_confirm = {
            let (state, flat, on_change, request) = (
                state.clone(),
                flat.clone(),
                on_change.clone(),
                request.clone(),
            );
            move |_: &Confirm, window: &mut Window, cx: &mut App| {
                if can_open && !open {
                    state.open_mode.set(Some(OpenMode::KeyboardFirst));
                } else if open && !has_search {
                    if let Some(idx) = state.highlighted.get()
                        && let Some(item) = flat.get(idx)
                        && !item.disabled
                        && let Some(on_change) = &on_change
                    {
                        on_change(&item.value, window, cx);
                    }
                    request(&false, window, cx);
                    cx.stop_propagation();
                }
            }
        };
        let trigger_pointer = {
            let state = state.clone();
            move |_: &gpui::MouseDownEvent, _: &mut Window, _: &mut App| {
                state.open_mode.set(Some(OpenMode::Pointer));
            }
        };

        let clear_button = show_clear.then(|| {
            let clear_label = translate(
                cx,
                "@astryx.selector.clearLabel",
                &[("label", self.label.as_ref().into())],
            );
            let on_clear = on_clear.clone();
            let trigger_handle = trigger_handle.clone();
            let state = state.clone();
            clear_button(
                named("clear"),
                clear_label,
                move |window, cx| {
                    state.typed.borrow_mut().0.clear();
                    if let Some(on_clear) = &on_clear {
                        on_clear(&(), window, cx);
                    }
                    window.focus(&trigger_handle, cx);
                },
                t,
                window,
                cx,
            )
        });

        let status_message = self.status.as_ref().and_then(|s| s.message_text().cloned());
        let trailing_icon: Option<AnyElement> =
            if let Some(status) = status_type.filter(|_| show_status_icon) {
                let icon_el = status_icon(status, t, icons, rem, false);
                if effective_status_variant == FieldStatusVariant::Tooltip {
                    if let Some(msg) = status_message {
                        Some(
                            Tooltip::new(named("status-tooltip"), icon_el)
                                .content(msg)
                                .into_any_element(),
                        )
                    } else {
                        Some(icon_el.into_any_element())
                    }
                } else {
                    Some(icon_el.into_any_element())
                }
            } else if !read_only {
                let indicator_props = [("state", if open { "expanded" } else { "collapsed" })];
                let indicator_style =
                    base.component(Component::SelectorIndicatorIcon, &indicator_props);
                let chevron_color = indicator_style
                    .color(Property::Color, t.color.icon_secondary)
                    .unwrap_or(t.color.icon_secondary);
                let chevron_size = indicator_style.length(Property::FontSize).unwrap_or(rem);
                let degrees = if open { 180.0 } else { 0.0 };
                Some(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(chevron_size))
                        .text_color(chevron_color.hsla())
                        .child(super::icon::current_color_icon(
                            Glyph::ChevronDown.of(icons),
                            chevron_size,
                            degrees,
                        ))
                        .into_any_element(),
                )
            } else {
                None
            };

        let placement = self.placement.unwrap_or(PopoverPlacement::Below);
        let gap = cx.tokens().space.s1;
        let placed = place(&id, placement, PopoverAlignment::Start, gap, window, cx);
        let min_popup_width = placed.trigger_width(cx);
        let measure_trigger = placed.clone();
        let measure_layer = placed.clone();

        let trigger_box = match self.variant {
            SelectorVariant::Input => {
                let focused = shows_focus(&trigger_handle, disabled, window);
                let frame = FieldFrame::new(t, &themed, status_type, focused, disabled);
                let bw = frame.border_width;
                let text_color = if has_value {
                    t.color.text_primary
                } else {
                    t.color.text_secondary
                };
                div()
                    .id(named("control"))
                    .group(group.clone())
                    .relative()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s2))
                    .min_h(px(min_h))
                    .pt(px(bw + pad_top))
                    .pb(px(bw + pad_bottom))
                    .pl(px(bw + pad_start))
                    .pr(px(bw + pad_end))
                    .font_stack(cx.theme().body_font())
                    .text_size(px(t.text.label.size))
                    .line_height(px(line_height))
                    .text_color(text_color.hsla())
                    .when(can_open, |this| this.cursor_pointer())
                    .child(frame.render(t, group))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap(px(t.space.s2))
                            .when(disabled, |this| this.opacity(0.5))
                            .when_some(leading_icon, |this, icon_el| {
                                this.child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .justify_center()
                                        .size(px(rem))
                                        .text_color(t.color.icon_secondary.hsla())
                                        .child(icon_el),
                                )
                            })
                            .child(
                                gpui::base::Button::new(named("trigger"))
                                    .role(Role::ComboBox)
                                    .track_focus(&trigger_handle)
                                    .accessibility_label(self.label.clone())
                                    .flex()
                                    .flex_1()
                                    .min_w_0()
                                    .justify_start()
                                    .items_center()
                                    .line_height(px(line_height))
                                    .when(can_open, |this| this.cursor_pointer())
                                    .child(trigger_text(display_text)),
                            )
                            .when(self.loading, |this| {
                                this.child(
                                    Spinner::new(named("spinner"))
                                        .size(SpinnerSize::Sm)
                                        .decorative(),
                                )
                            })
                            .children(clear_button)
                            .children(trailing_icon),
                    )
            }
            SelectorVariant::Secondary | SelectorVariant::Ghost => {
                let default_text = if has_value {
                    t.color.text_primary
                } else {
                    t.color.text_secondary
                };
                let themed_text = themed.color(Property::Color, default_text);
                let text_color = if has_value {
                    themed_text.unwrap_or(t.color.text_primary)
                } else {
                    t.color.text_secondary
                };
                let resting_bg = match self.variant {
                    SelectorVariant::Secondary => themed
                        .color(Property::BackgroundColor, text_color)
                        .unwrap_or(t.color.neutral),
                    SelectorVariant::Ghost => themed
                        .color(Property::BackgroundColor, text_color)
                        .unwrap_or(Color::rgba(0)),
                    SelectorVariant::Input => unreachable!(),
                };
                let frame = ThemedBox::new(&themed, t.radius.element, text_color);
                let bw = frame.border.0;
                let hover_bg = themed
                    .state(":hover")
                    .color(Property::BackgroundColor, text_color)
                    .unwrap_or_else(|| t.color.overlay_hover.over(resting_bg));
                let active_bg = t.color.overlay_pressed.over(resting_bg);
                let radius = frame.corners[0];

                div()
                    .id(named("control"))
                    .group(group)
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s2))
                    .min_h(px(min_h))
                    .pt(px(pad_top))
                    .pb(px(pad_bottom))
                    .pl(px(pad_start))
                    .pr(px(pad_end))
                    .map(|this| frame.apply(this))
                    .bg(resting_bg.hsla())
                    .font_stack(cx.theme().body_font())
                    .text_size(px(t.text.label.size))
                    .line_height(px(line_height))
                    .font_weight(FontWeight(t.font.weight.medium))
                    .text_color(text_color.hsla())
                    .when(disabled, |this| this.opacity(0.5))
                    .when(can_open, |this| {
                        this.cursor_pointer()
                            .hover(move |s| s.bg(hover_bg.hsla()))
                            .active(move |s| s.bg(active_bg.hsla()))
                    })
                    .when_some(leading_icon, |this, icon_el| {
                        this.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(rem))
                                .text_color(t.color.icon_secondary.hsla())
                                .child(icon_el),
                        )
                    })
                    .child(
                        gpui::base::Button::new(named("trigger"))
                            .role(Role::ComboBox)
                            .track_focus(&trigger_handle)
                            .accessibility_label(self.label.clone())
                            .flex()
                            .flex_1()
                            .min_w_0()
                            .justify_start()
                            .items_center()
                            .line_height(px(line_height))
                            .when(can_open, |this| this.cursor_pointer())
                            .child(trigger_text(display_text)),
                    )
                    .when(self.loading, |this| {
                        this.child(
                            Spinner::new(named("spinner"))
                                .size(SpinnerSize::Sm)
                                .decorative(),
                        )
                    })
                    .children(clear_button)
                    .children(trailing_icon)
                    .children(trigger_focus.ring(t, t.focus.outline_color, radius, bw))
            }
        };

        if !open {
            entrance(id.clone(), false, gap, window, cx);
        }
        let toward = toward(placed.side, cx);

        let popup_id = id.clone();
        let selector_label = self.label.clone();
        let size = self.size;
        let variant = self.variant;
        let indicator_position = self.indicator_position;
        let loading = self.loading;
        let search_placeholder = self
            .search_placeholder
            .unwrap_or_else(|| translate(cx, "@astryx.selector.searchPlaceholder", &[]));
        let empty_text = self
            .empty_text
            .unwrap_or_else(|| translate(cx, "@astryx.selector.empty", &[]));
        let empty_search_text = self
            .empty_search_text
            .unwrap_or_else(|| translate(cx, "@astryx.selector.emptySearchResults", &[]));
        let shown = state.clone();

        let popover = gpui::base::Popover::new(id.clone())
            .anchor(anchor(placement, PopoverAlignment::Start))
            .offset(px(gap))
            .when_some(placed.boundary, gpui::base::Popover::boundary)
            .default_open(default_open)
            .open(open)
            .when(!has_search, |p| p.track_focus(&trigger_handle))
            .on_open_change({
                let request = request.clone();
                move |next, window, cx| request(next, window, cx)
            })
            .trigger_with(move |is_open, _, _| {
                if !is_open {
                    shown.shown.set(false);
                }
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .when(variant == SelectorVariant::Input, |this| this.w_full())
                    .capture_key_down(trigger_keys)
                    .capture_action(trigger_confirm)
                    .capture_any_mouse_down(trigger_pointer)
                    .child(trigger_box)
                    .child(measure_trigger.measure_trigger(is_open))
                    .into_any_element()
            })
            .content(move |_, window, cx| {
                let opening = !state.shown.replace(true);
                let named =
                    |name: &str| ElementId::NamedChild(Arc::new(popup_id.clone()), name.into());
                let list_focus = window
                    .use_keyed_state(named("listbox"), cx, |_, cx| {
                        cx.focus_handle().tab_stop(false)
                    })
                    .read(cx)
                    .clone();

                let query_str = state.query.borrow().clone();
                let query_lower = if has_search {
                    query_str.to_lowercase()
                } else {
                    String::new()
                };
                let filtered: Vec<FlatOption> = flat
                    .iter()
                    .filter(|item| matches_query(&item.label_lower, &query_lower))
                    .cloned()
                    .collect();
                let filtered_rc = Rc::new(filtered);

                let open_mode = if opening {
                    let mode = state.open_mode.take();
                    match mode {
                        Some(OpenMode::KeyboardFirst | OpenMode::KeyboardLast) => {
                            let from_end = mode == Some(OpenMode::KeyboardLast);
                            state.highlighted.set(find_opening_index(
                                &filtered_rc,
                                current_value.as_ref(),
                                from_end,
                            ));
                            state.keyboard_highlight.set(true);
                        }
                        Some(OpenMode::Pointer) if !has_search => {
                            state.highlighted.set(find_opening_index(
                                &filtered_rc,
                                current_value.as_ref(),
                                false,
                            ));
                            state.keyboard_highlight.set(false);
                        }
                        _ => {
                            state.highlighted.set(None);
                            state.keyboard_highlight.set(false);
                        }
                    }
                    mode
                } else {
                    None
                };

                // Keep highlight valid across filter changes.
                if let Some(hi) = state.highlighted.get()
                    && (hi >= filtered_rc.len() || filtered_rc[hi].disabled)
                {
                    state.highlighted.set(None);
                }

                let base = cx.tokens();
                let popup_scoped = scoped_tokens(base, Component::SelectorPopup, &[], cx);
                let t = popup_scoped.unwrap_or(base);
                let icons = &cx.theme().astryx().icons;
                let rem = f32::from(window.rem_size());

                // Optional search input.
                let search_slot = has_search.then(|| {
                    let search_label = translate(cx, "@astryx.selector.searchOptions", &[]);
                    let slot = window.use_keyed_state(named("search-slot"), cx, |window, cx| {
                        EditorSlot::<InputState>::new(
                            TextEntryTraits {
                                enter_key_hint: Some(super::EnterKeyHint::Search),
                                auto_correct: Some(false),
                                ..Default::default()
                            },
                            window,
                            cx,
                        )
                    });
                    let state_change = state.clone();
                    let sync = Sync {
                        config: EngineConfig {
                            placeholder: search_placeholder.clone(),
                            label: search_label,
                            disabled: false,
                            read_only: false,
                            masked: false,
                            rows: 1,
                        },
                        style: editor_style(t),
                        paddings: Default::default(),
                        value: query_str.clone(),
                        handlers: Handlers {
                            change: Some(Rc::new(move |next: &SharedString, window, _| {
                                *state_change.query.borrow_mut() = next.clone();
                                state_change.highlighted.set(None);
                                window.refresh();
                            })),
                            ..Handlers::default()
                        },
                        traits: TextEntryTraits {
                            enter_key_hint: Some(super::EnterKeyHint::Search),
                            auto_correct: Some(false),
                            ..Default::default()
                        },
                        autofocus: false,
                    };
                    slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
                    slot.read(cx).editor.clone()
                });

                let search_focus = search_slot.as_ref().map(|ed| ed.read(cx).focus_handle(cx));
                state.inside.set(
                    list_focus.contains_focused(window, cx)
                        || search_focus.as_ref().is_some_and(|f| f.is_focused(window)),
                );
                if open_mode.is_some()
                    && let Some(target) = search_focus
                {
                    window.defer(cx, move |window, cx| window.focus(&target, cx));
                }

                let pad_inline = if variant == SelectorVariant::Input {
                    t.space.s1 + t.size.border_width
                } else {
                    t.space.s1
                };

                let search_row = search_slot.map(|editor| {
                    let _ = base.component(Component::SelectorSearch, &[]);
                    let sf = editor.read(cx).focus_handle(cx);
                    let kb_focus = is_focus_visible(&sf, window);
                    let ring = gpui::BoxShadow {
                        color: t.color.accent.hsla(),
                        offset: gpui::point(px(0.0), px(0.0)),
                        blur_radius: px(0.0),
                        spread_radius: px(2.0),
                        inset: true,
                    };
                    let state_clear = state.clone();
                    let sf_clear = sf;
                    let has_query = !query_str.is_empty();
                    let clear_btn = has_query.then(|| {
                        let search_options = translate(cx, "@astryx.selector.searchOptions", &[]);
                        let clear_label = translate(
                            cx,
                            "@astryx.textInput.clearLabel",
                            &[("label", search_options.as_ref().into())],
                        );
                        let hover_bg = t.color.overlay_hover.hsla();
                        gpui::base::Button::new(named("search-clear"))
                            .accessibility_label(clear_label)
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .w(px(CLEAR_BUTTON_HEIGHT))
                            .h(px(CLEAR_BUTTON_HEIGHT))
                            .rounded(px(t.radius.element))
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(move |_, window, cx| {
                                *state_clear.query.borrow_mut() = SharedString::default();
                                state_clear.highlighted.set(None);
                                window.focus(&sf_clear, cx);
                                window.refresh();
                            })
                            .child(icon(
                                Glyph::Close.of(icons),
                                rem,
                                t.color.icon_secondary.hsla(),
                            ))
                    });
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div().py(px(t.space.s1)).px(px(pad_inline)).child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(t.space.s2))
                                    .w_full()
                                    .py(px(t.space.s1_5))
                                    .px(px(t.space.s2))
                                    .rounded(px(t.radius.element))
                                    .when(kb_focus, |this| this.shadow(vec![ring]))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_none()
                                            .items_center()
                                            .size(px(rem))
                                            .child(icon(
                                                Glyph::Search.of(icons),
                                                rem,
                                                t.color.icon_secondary.hsla(),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .font_stack(cx.theme().body_font())
                                            .type_style(&t.text.label)
                                            .child(Input::new(&editor)),
                                    )
                                    .children(clear_btn),
                            ),
                        )
                        .child(Divider::horizontal())
                });

                let highlighted = state.highlighted.get();
                let kb_highlight = state.keyboard_highlight.get();
                let is_searching = has_search && !query_lower.is_empty();
                let mut list_children: Vec<AnyElement> = Vec::new();
                if filtered_rc.is_empty() && !loading {
                    let _ = base.component(Component::SelectorEmptyState, &[]);
                    let msg = if is_searching {
                        empty_search_text.clone()
                    } else {
                        empty_text.clone()
                    };
                    list_children.push(
                        div()
                            .p(px(t.space.s3))
                            .flex()
                            .justify_center()
                            .font_stack(cx.theme().body_font())
                            .type_style(&t.text.label)
                            .font_weight(FontWeight(t.font.weight.normal))
                            .text_color(t.color.text_secondary.hsla())
                            .child(msg)
                            .into_any_element(),
                    );
                } else {
                    let mut flat_idx = 0usize;
                    let mut group_idx = 0usize;
                    let make_row = |opt: SelectorOption,
                                    idx: usize,
                                    popup_id: &ElementId,
                                    on_change: &Option<SelectHandler>,
                                    request: &OpenChangeHandler,
                                    state: &Rc<SelectorState>| {
                        let selected = current_value.as_ref() == Some(&opt.value);
                        let is_hl = highlighted == Some(idx);
                        let is_kb_hl = is_hl && kb_highlight;
                        let val = opt.value.clone();
                        let opt_disabled = opt.disabled;
                        let on_change = on_change.clone();
                        let request = request.clone();
                        let state_hover = state.clone();
                        OptionRow {
                            id: ElementId::NamedChild(
                                Arc::new(popup_id.clone()),
                                format!("opt-{idx}").into(),
                            ),
                            option: opt,
                            size,
                            indicator_position,
                            selected,
                            highlighted: is_hl,
                            keyboard_highlighted: is_kb_hl,
                            on_select: Rc::new(move |window, cx| {
                                if opt_disabled {
                                    return;
                                }
                                if let Some(on_change) = &on_change {
                                    on_change(&val, window, cx);
                                }
                                request(&false, window, cx);
                            }),
                            on_hover: Rc::new(move |window, _| {
                                if !opt_disabled
                                    && (state_hover.highlighted.get() != Some(idx)
                                        || state_hover.keyboard_highlight.get())
                                {
                                    state_hover.highlighted.set(Some(idx));
                                    state_hover.keyboard_highlight.set(false);
                                    window.refresh();
                                }
                            }),
                        }
                        .into_any_element()
                    };

                    for entry in entries {
                        match entry {
                            SelectorEntry::Divider => {
                                if !is_searching {
                                    list_children.push(
                                        div()
                                            .my(px(t.space.s1))
                                            .child(Divider::horizontal())
                                            .into_any_element(),
                                    );
                                }
                            }
                            SelectorEntry::Section(section) => {
                                let mut rows = Vec::new();
                                for opt in section.options {
                                    if is_searching
                                        && !matches_query(&opt.label.to_lowercase(), &query_lower)
                                    {
                                        continue;
                                    }
                                    rows.push(make_row(
                                        opt, flat_idx, &popup_id, &on_change, &request, &state,
                                    ));
                                    flat_idx += 1;
                                }
                                if !rows.is_empty() {
                                    group_idx += 1;
                                    let _ = base.component(Component::SelectorSectionHeading, &[]);
                                    list_children.push(
                                        div()
                                            .id(ElementId::NamedChild(
                                                Arc::new(popup_id.clone()),
                                                format!("section-{group_idx}").into(),
                                            ))
                                            .role(Role::Group)
                                            .when_some(section.title.clone(), |this, title| {
                                                this.aria_label(title)
                                            })
                                            .flex()
                                            .flex_col()
                                            .when_some(section.title, |this, title| {
                                                this.child(
                                                    div()
                                                        .py(px(t.space.s1))
                                                        .px(px(t.space.s2))
                                                        .font_stack(cx.theme().body_font())
                                                        .type_style(&t.text.supporting)
                                                        .font_weight(FontWeight(
                                                            t.font.weight.normal,
                                                        ))
                                                        .text_color(t.color.text_secondary.hsla())
                                                        .child(title),
                                                )
                                            })
                                            .children(rows)
                                            .into_any_element(),
                                    );
                                }
                            }
                            SelectorEntry::Option(opt) => {
                                if is_searching
                                    && !matches_query(&opt.label.to_lowercase(), &query_lower)
                                {
                                    continue;
                                }
                                list_children.push(make_row(
                                    opt, flat_idx, &popup_id, &on_change, &request, &state,
                                ));
                                flat_idx += 1;
                            }
                        }
                    }
                }

                // Keyboard actions inside the popup.
                let move_hl = |motion: Motion| {
                    let (state, items) = (state.clone(), filtered_rc.clone());
                    move |window: &mut Window, _: &mut App| {
                        let next = step_highlight(&items, state.highlighted.get(), motion);
                        state.highlighted.set(next);
                        state.keyboard_highlight.set(true);
                        window.refresh();
                    }
                };
                let (next_hl, prev_hl, first_hl, last_hl) = (
                    move_hl(Motion::Next),
                    move_hl(Motion::Previous),
                    move_hl(Motion::First),
                    move_hl(Motion::Last),
                );
                let select_hl = {
                    let (state, items, on_change, request) = (
                        state.clone(),
                        filtered_rc.clone(),
                        on_change.clone(),
                        request.clone(),
                    );
                    move |window: &mut Window, cx: &mut App| {
                        if let Some(idx) = state.highlighted.get()
                            && let Some(item) = items.get(idx)
                            && !item.disabled
                        {
                            if let Some(on_change) = &on_change {
                                on_change(&item.value, window, cx);
                            }
                            request(&false, window, cx);
                        }
                    }
                };
                let popup_keys = {
                    let (state, items, select_hl) = (state.clone(), filtered_rc.clone(), select_hl);
                    move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                        let key = event.keystroke.key.as_str();
                        if key == "enter" || (!has_search && key == "space") {
                            select_hl(window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        if !has_search
                            && let Some(ch) = printable_char(event)
                            && let Some(idx) =
                                typeahead_match(&items, state.highlighted.get(), &state, ch)
                        {
                            state.highlighted.set(Some(idx));
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                    }
                };

                let entering = entrance(popup_id.clone(), true, gap, window, cx);
                let radius = t.radius.container;
                let viewport = window.viewport_size();
                let room = viewport.width - px(2.0 * t.space.s4);
                let max_h = px(MAX_HEIGHT).min(viewport.height - px(2.0 * t.space.s4));
                let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
                    .into_iter()
                    .partition(|shadow| shadow.inset);

                let listbox = div()
                    .id(named("options"))
                    .role(Role::ListBox)
                    .aria_label(selector_label.clone())
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .py(px(t.space.s1))
                    .px(px(pad_inline))
                    .max_h(max_h)
                    .overflow_y_scroll()
                    .children(list_children);

                let panel = div()
                    .id(named("panel"))
                    .track_focus(&list_focus)
                    .key_context(if has_search {
                        SEARCH_CONTEXT
                    } else {
                        LISTBOX_CONTEXT
                    })
                    .on_action(move |_: &SelectDown, window, cx| next_hl(window, cx))
                    .on_action(move |_: &SelectUp, window, cx| prev_hl(window, cx))
                    .on_action(move |_: &SelectFirst, window, cx| first_hl(window, cx))
                    .on_action(move |_: &SelectLast, window, cx| last_hl(window, cx))
                    .on_key_down(popup_keys)
                    .flex()
                    .flex_col()
                    .children(search_row)
                    .child(listbox);

                let surface = div()
                    .relative()
                    .left(px(toward.0 * entering.step))
                    .top(px(toward.1 * entering.step))
                    .when(entering.opacity < 1.0, |this| {
                        this.opacity(entering.opacity)
                    })
                    .flex()
                    .flex_col()
                    .rounded(px(radius))
                    .bg(t.color.background_popover.hsla())
                    .max_w(room)
                    .min_w(min_popup_width.min(room))
                    .when(!outset.is_empty(), |this| {
                        this.child(drop_shadows(outset, [radius; 4], 0.0))
                    })
                    .when(!inset.is_empty(), |this| {
                        this.child(padding_box(0.0, [radius; 4]).shadow(inset))
                    })
                    .child(fade::publish_backdrop(
                        t.color.background_popover,
                        panel,
                        cx,
                    ))
                    .child(measure_layer.measure_layer());

                scope(popup_scoped, surface)
            });

        let overlap = self.size.element(t) / 2.0;
        let field_status = self
            .status
            .and_then(|status| match effective_status_variant {
                FieldStatusVariant::Attached => status.attached(overlap),
                FieldStatusVariant::Detached => status.detached(),
                FieldStatusVariant::Tooltip => None,
            });

        // Astryx's disabled-reason tooltip, on the trigger.
        let popover = match self.disabled_message.filter(|_| disabled) {
            Some(message) => Tooltip::new(named("disabled-message"), popover)
                .content(message)
                .trigger_style(gpui::StyleRefinement::default().flex().flex_col())
                .into_any_element(),
            None => popover.into_any_element(),
        };
        let wrapped = Field {
            description: self.description,
            label_tooltip: self
                .label_tooltip
                .map(|help| (named("label-tooltip"), help)),
            label_hidden: self.label_hidden,
            disabled,
            optionality: Optionality::new(self.optional, self.required),
            status: field_status,
            ..Field::new(self.label)
        }
        .render(popover, cx)
        .when_some(self.width, |this, width| this.w(width));

        scope(scoped, wrapped)
    }
}

#[derive(IntoElement)]
struct OptionRow {
    id: ElementId,
    option: SelectorOption,
    size: ElementSize,
    indicator_position: SelectorIndicatorPosition,
    selected: bool,
    highlighted: bool,
    keyboard_highlighted: bool,
    on_select: Rc<dyn Fn(&mut Window, &mut App)>,
    on_hover: Rc<dyn Fn(&mut Window, &mut App)>,
}

impl RenderOnce for OptionRow {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let mut props = vec![("size", self.size.astryx_name())];
        if self.highlighted {
            props.push(("highlighted", "highlighted"));
        }
        if self.selected {
            props.push(("selected", "selected"));
        }
        if self.option.disabled {
            props.push(("disabled", "disabled"));
        }
        let t = scoped_tokens(base, Component::SelectorOptionRow, &props, cx).unwrap_or(base);
        let _ = base.component(Component::SelectorOption, &[]);
        let _ = base.component(Component::SelectorCheck, &[]);
        let icons = &cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());
        let option_icon = self.option.take_icon(icons, rem);
        let block = match self.size {
            ElementSize::Sm => t.space.s1,
            ElementSize::Md => t.space.s1_5,
            ElementSize::Lg => t.space.s2,
        };
        let radius = t.radius.element;
        let disabled = self.option.disabled;
        let on_select = self.on_select;
        let on_hover = self.on_hover;

        let mark = self.selected.then(|| {
            let check_color = if disabled {
                t.color.icon_disabled
            } else {
                t.color.accent
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .min_w(px(rem))
                .child(icon(Glyph::Check.of(icons), rem, check_color.hsla()))
        });

        let text_block = match self.option.layout {
            SelectorOptionLayout::Stacked => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .type_style(&t.text.body)
                        .font_weight(FontWeight(if self.selected {
                            t.font.weight.medium
                        } else {
                            t.font.weight.normal
                        }))
                        .text_color(t.color.text_primary.hsla())
                        .child(self.option.label),
                )
                .when_some(self.option.description, |this, desc| {
                    this.child(
                        div()
                            .type_style(&t.text.supporting)
                            .font_weight(FontWeight(t.font.weight.normal))
                            .text_color(t.color.text_secondary.hsla())
                            .child(desc),
                    )
                }),
            SelectorOptionLayout::Inline => div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(t.space.s1))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex_none()
                        .type_style(&t.text.body)
                        .font_weight(FontWeight(if self.selected {
                            t.font.weight.medium
                        } else {
                            t.font.weight.normal
                        }))
                        .text_color(t.color.text_primary.hsla())
                        .child(self.option.label),
                )
                .when_some(self.option.description, |this, desc| {
                    this.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .type_style(&t.text.supporting)
                            .font_weight(FontWeight(t.font.weight.normal))
                            .text_color(t.color.text_secondary.hsla())
                            .child(desc),
                    )
                }),
        };

        // Astryx's option is an `Item` the row does not stretch, so end
        // content follows the text and the mark takes the row's end.
        let content = div()
            .flex()
            .flex_initial()
            .min_w_0()
            .items_center()
            .gap(px(t.space.s2))
            .when_some(option_icon, |this, icon_el| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(rem))
                        .text_color(t.color.icon_secondary.hsla())
                        .child(icon_el),
                )
            })
            .child(text_block)
            .when_some(self.option.end_content, |this, end| {
                this.child(div().flex().flex_none().items_center().child(end))
            });

        let ring = self.keyboard_highlighted.then(|| {
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .border(px(t.focus.outline_width))
                .border_color(t.focus.outline_color.hsla())
        });

        div()
            .id(self.id)
            .role(Role::ListItem)
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .w_full()
            .py(px(block))
            .px(px(t.space.s2))
            .rounded(px(radius))
            .font_stack(cx.theme().body_font())
            .when(self.highlighted, |this| {
                this.bg(t.color.overlay_hover.hsla())
            })
            .when(disabled, |this| this.opacity(0.5))
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .on_mouse_move(move |_, window, cx| on_hover(window, cx))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| on_select(window, cx))
            })
            .map(|this| match self.indicator_position {
                SelectorIndicatorPosition::Start => this.children(mark).child(content),
                SelectorIndicatorPosition::End => this
                    .child(content)
                    .children(mark.map(|mark| mark.ml_auto())),
            })
            .children(ring)
    }
}

/// The trigger's value or placeholder on one line, cut with an ellipsis
/// where Chrome cuts it.
fn trigger_text(text: SharedString) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .child(truncated_line(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_builder() {
        let selector = Selector::new("fruit", "Fruit")
            .value("apple")
            .placeholder("Pick one")
            .description("Your favorite")
            .size(ElementSize::Lg)
            .variant(SelectorVariant::Secondary)
            .disabled(true)
            .read_only(true)
            .loading(true)
            .label_hidden(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Required"))
            .status_variant(FieldStatusVariant::Detached)
            .width(px(220.0))
            .start_icon("F")
            .has_clear(true)
            .has_search(true)
            .search_placeholder("Filter...")
            .empty_text("Nothing")
            .empty_search_text("No match")
            .indicator_position(SelectorIndicatorPosition::Start)
            .placement(PopoverPlacement::Above)
            .open(true)
            .default_open(true)
            .option(
                SelectorOption::new("apple", "Apple")
                    .description("Sweet")
                    .disabled(false)
                    .layout(SelectorOptionLayout::Inline)
                    .end_content("A"),
            )
            .option(SelectorDivider::new())
            .option(SelectorSection::new().title("More").option("Banana"))
            .on_change(|_, _, _| {})
            .on_clear(|_, _, _| {})
            .on_open_change(|_, _, _| {});
        assert_eq!(selector.value.as_deref(), Some("apple"));
        assert_eq!(selector.size, ElementSize::Lg);
        assert_eq!(selector.variant, SelectorVariant::Secondary);
        assert!(selector.disabled && selector.read_only && selector.loading);
        assert!(selector.has_clear && selector.has_search && selector.default_open);
        assert_eq!(selector.entries.len(), 3);
        assert_eq!(
            selector.indicator_position,
            SelectorIndicatorPosition::Start
        );
    }

    #[test]
    fn named_icons_replace_elements() {
        let selector = Selector::new("view", "View")
            .start_icon("F")
            .start_icon_named("search");
        assert!(selector.start_icon.is_none());
        assert_eq!(selector.start_glyph, Some(Glyph::Search));
        let option = SelectorOption::new("list", "List").icon_named("funnel");
        assert_eq!(option.glyph, Some(Glyph::Funnel));
        let option = option.icon("L");
        assert!(option.glyph.is_none() && option.icon.is_some());
    }
}
