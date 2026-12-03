//! Astryx's `DropdownMenu`: a button that opens a menu of actions, toggles
//! and choices.
//!
//! `gpui-base` has no menu primitive. Its `Popover` hosts the menu (layer,
//! Escape, a click outside, focus given back to the trigger) and its
//! `Button` is each row (pointer, Enter and Space, the row's role); this
//! module adds what Astryx's `useInternalListFocus` adds on the web: arrow
//! keys, Home, End and typeahead moving focus between rows, and focus
//! following the pointer.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use astryx_tokens::Component;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement, KeyBinding, KeyDownEvent, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    base::{
        CheckboxState,
        actions::{Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectUp},
    },
    canvas, div,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    Button, ControlSize, Divider, ElementSize, PopoverAlignment, PopoverPlacement, checkbox,
    drop_shadows,
    focus::{ControlFocus, hover_group, is_focus_visible},
    icon::{Glyph, current_color_icon},
    padding_box,
    popover::{anchor, toward},
    radio,
    tooltip::entrance,
};
use crate::{
    AstryxStyled as _,
    components::{AstryxValue as _, astryx_values},
    fade::{self, Fade},
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The menu's height cap without [`DropdownMenu::menu_max_height`]
/// (`maxBlockSize: min(300px, …)` in `DropdownMenu.tsx`).
const MAX_HEIGHT: f32 = 300.0;

/// The menu's key context, under `gpui-base`'s `PopoverContent`.
const CONTEXT: &str = "DropdownMenu";

/// Binds the menu's keys to `gpui-base`'s actions, so an app's keymap can
/// rebind them: the arrows, Home and End move between rows, and Tab or
/// Shift-Tab cancel the menu, as on the web, instead of moving focus out of
/// the open menu.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("tab", Cancel, Some(CONTEXT)),
        KeyBinding::new("shift-tab", Cancel, Some(CONTEXT)),
    ]);
}

/// How long typed characters build one typeahead search.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(500);

/// A [`DropdownMenuItem`]'s emphasis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DropdownMenuItemVariant {
    #[default]
    Default,
    /// An irreversible action: error-colored text.
    Destructive,
}

astryx_values!(DropdownMenuItemVariant { Default => "default", Destructive => "destructive" });

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A row that runs an action.
pub struct DropdownMenuItem {
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    end_content: Option<AnyElement>,
    on_click: Option<ClickHandler>,
    href: Option<SharedString>,
    disabled: bool,
    variant: DropdownMenuItemVariant,
    close_on_select: bool,
}

impl DropdownMenuItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            icon: None,
            end_content: None,
            on_click: None,
            href: None,
            disabled: false,
            variant: DropdownMenuItemVariant::default(),
            close_on_select: true,
        }
    }

    /// A second line in supporting type.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Drawn before the label in a 1rem box, in the secondary text color
    /// (the error color for a destructive row).
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Drawn at the row's end, such as a [`Kbd`](super::Kbd) shortcut.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Makes the row a link that opens with the platform, after
    /// [`on_click`](Self::on_click).
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: DropdownMenuItemVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Whether choosing the row closes the menu (on by default).
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }
}

/// A row that toggles a setting, with a checkbox. Controlled:
/// [`on_change`](Self::on_change) reports the next value.
pub struct DropdownMenuCheckboxItem {
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    end_content: Option<AnyElement>,
    checked: bool,
    on_change: Option<OpenChange>,
    disabled: bool,
    close_on_select: bool,
}

impl DropdownMenuCheckboxItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            icon: None,
            end_content: None,
            checked: false,
            on_change: None,
            disabled: false,
            close_on_select: false,
        }
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Called with the value the user asks for, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether toggling closes the menu (off by default, so several
    /// settings can change at once).
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }
}

/// One choice of a [`DropdownMenuRadioGroup`].
pub struct DropdownMenuRadioItem {
    value: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    end_content: Option<AnyElement>,
    disabled: bool,
}

impl DropdownMenuRadioItem {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            icon: None,
            end_content: None,
            disabled: false,
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Rows choosing one value, each with a radio. Controlled:
/// [`on_change`](Self::on_change) reports the chosen value.
pub struct DropdownMenuRadioGroup {
    label: SharedString,
    value: Option<SharedString>,
    on_change: Option<SelectHandler>,
    close_on_select: bool,
    items: Vec<DropdownMenuRadioItem>,
}

impl DropdownMenuRadioGroup {
    /// `label` names the group for assistive technology.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: None,
            on_change: None,
            close_on_select: true,
            items: Vec::new(),
        }
    }

    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Whether choosing closes the menu (on by default).
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }

    #[must_use]
    pub fn child(mut self, item: DropdownMenuRadioItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn children(mut self, items: impl IntoIterator<Item = DropdownMenuRadioItem>) -> Self {
        self.items.extend(items);
        self
    }
}

/// Rows under an optional heading, which names the group.
#[derive(Default)]
pub struct DropdownMenuGroup {
    title: Option<SharedString>,
    entries: Vec<DropdownMenuEntry>,
}

impl DropdownMenuGroup {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into()).filter(|title: &SharedString| !title.is_empty());
        self
    }

    #[must_use]
    pub fn child(mut self, entry: impl Into<DropdownMenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    #[must_use]
    pub fn children<E: Into<DropdownMenuEntry>>(
        mut self,
        entries: impl IntoIterator<Item = E>,
    ) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }
}

/// A rule between rows.
#[derive(Clone, Copy, Debug, Default)]
pub struct DropdownMenuDivider;

impl DropdownMenuDivider {
    pub fn new() -> Self {
        Self
    }
}

// Rows are data a menu reads, not elements; they chain as elements do.
impl gpui::prelude::FluentBuilder for DropdownMenuItem {}
impl gpui::prelude::FluentBuilder for DropdownMenuCheckboxItem {}
impl gpui::prelude::FluentBuilder for DropdownMenuRadioItem {}
impl gpui::prelude::FluentBuilder for DropdownMenuRadioGroup {}
impl gpui::prelude::FluentBuilder for DropdownMenuGroup {}

/// Anything a [`DropdownMenu`] or a [`DropdownMenuGroup`] holds.
pub enum DropdownMenuEntry {
    Item(DropdownMenuItem),
    Checkbox(DropdownMenuCheckboxItem),
    Radio(DropdownMenuRadioGroup),
    Group(DropdownMenuGroup),
    Divider,
}

impl From<DropdownMenuItem> for DropdownMenuEntry {
    fn from(item: DropdownMenuItem) -> Self {
        Self::Item(item)
    }
}

impl From<DropdownMenuCheckboxItem> for DropdownMenuEntry {
    fn from(item: DropdownMenuCheckboxItem) -> Self {
        Self::Checkbox(item)
    }
}

impl From<DropdownMenuRadioGroup> for DropdownMenuEntry {
    fn from(group: DropdownMenuRadioGroup) -> Self {
        Self::Radio(group)
    }
}

impl From<DropdownMenuGroup> for DropdownMenuEntry {
    fn from(group: DropdownMenuGroup) -> Self {
        Self::Group(group)
    }
}

impl From<DropdownMenuDivider> for DropdownMenuEntry {
    fn from(_: DropdownMenuDivider) -> Self {
        Self::Divider
    }
}

/// Astryx's dropdown menu: a [`Button`] with a chevron that opens a menu
/// of rows below it.
///
/// Clicking the button, or Enter, Space or Down on it, opens the menu; Up
/// opens it on the last row. In the menu, the arrow keys, Home and End
/// move between rows (wrapping), typing jumps to the next row starting
/// with what was typed, Enter or Space chooses a row, and Escape, Tab or a
/// click outside close it, giving focus back to the button. Rows follow
/// the pointer as the keyboard does. The menu is uncontrolled unless
/// [`open`](Self::open) is set.
///
/// ```no_run
/// # use gpui_astryx::*;
/// DropdownMenu::new("actions")
///     .button(Button::new("actions-button", "Actions"))
///     .child(DropdownMenuItem::new("Edit").on_click(|_, _, _| println!("edit")))
///     .child(DropdownMenuDivider::new())
///     .child(
///         DropdownMenuItem::new("Delete").variant(DropdownMenuItemVariant::Destructive),
///     );
/// ```
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    button: Option<Button>,
    trigger: Option<AnyElement>,
    has_chevron: bool,
    open: Option<bool>,
    on_open_change: Option<OpenChange>,
    menu_width: Option<Pixels>,
    menu_max_height: Option<Pixels>,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    entries: Vec<DropdownMenuEntry>,
}

impl DropdownMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            button: None,
            trigger: None,
            has_chevron: true,
            open: None,
            on_open_change: None,
            menu_width: None,
            menu_max_height: None,
            placement: PopoverPlacement::default(),
            alignment: PopoverAlignment::default(),
            entries: Vec::new(),
        }
    }

    /// The button that opens the menu; its label names the menu and its
    /// size sizes the rows. Without one, a secondary button labeled with
    /// Astryx's `@astryx.dropdownMenu.label`, "Menu".
    #[must_use]
    pub fn button(mut self, button: Button) -> Self {
        self.button = Some(button);
        self
    }

    /// Any element in place of the button, drawn as is (Astryx's
    /// `renderTrigger`): clicking it, or Enter, Space or Down while it has
    /// focus, opens the menu.
    #[must_use]
    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    /// Whether the button ends with a chevron (on by default; never on an
    /// icon-only button).
    #[must_use]
    pub fn has_chevron(mut self, has_chevron: bool) -> Self {
        self.has_chevron = has_chevron;
        self
    }

    /// Shows the menu while `open`, whatever the user does; report their
    /// requests with [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with the open state the user asks for, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The menu's least width. Without it the menu is at least as wide as
    /// its trigger. Either way it grows to fit its rows and keeps the
    /// spacing scale's step 4 from each window edge.
    #[must_use]
    pub fn menu_width(mut self, width: impl Into<Pixels>) -> Self {
        self.menu_width = Some(width.into());
        self
    }

    /// The menu's greatest height (300px by default); taller menus scroll.
    #[must_use]
    pub fn menu_max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.menu_max_height = Some(height.into());
        self
    }

    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    #[must_use]
    pub fn alignment(mut self, alignment: PopoverAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    #[must_use]
    pub fn child(mut self, entry: impl Into<DropdownMenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    #[must_use]
    pub fn children<E: Into<DropdownMenuEntry>>(
        mut self,
        entries: impl IntoIterator<Item = E>,
    ) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }
}

/// Which row focus lands on as the menu opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    First,
    Last,
}

#[derive(Default)]
struct MenuState {
    /// Whether the menu showed in the last frame, to catch it opening.
    shown: Cell<bool>,
    /// Set by a key that opens the menu; a pointer clears it, leaving
    /// focus on the menu itself.
    pending: Cell<Option<Edge>>,
    /// The typeahead search so far and when it was last typed.
    typed: RefCell<(String, Option<Instant>)>,
    /// Whether the menu was open in the last render, to catch it closing.
    was_open: Cell<bool>,
    /// What had focus as the menu opened, which gets it back as it closes.
    opener: RefCell<Option<FocusHandle>>,
    /// Whether focus was in the menu in its last frame.
    inside: Cell<bool>,
}

/// A focusable row, for keyboard navigation.
struct RowStop {
    focus: FocusHandle,
    label: String,
}

impl RenderOnce for DropdownMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let named = |name: &str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let internal = window.use_keyed_state(named("open"), cx, |_, _| false);
        let open = self.open.unwrap_or(*internal.read(cx));
        let state = window
            .use_keyed_state(named("state"), cx, |_, _| Rc::new(MenuState::default()))
            .read(cx)
            .clone();
        let was_open = state.was_open.replace(open);
        if open && !was_open {
            *state.opener.borrow_mut() = window.focused(cx);
        } else if !open && was_open {
            // `gpui-base` gives focus back when it dismisses the menu itself
            // (Escape, a click outside), not when a chosen row closes it.
            let opener = state.opener.borrow_mut().take();
            let inside = state.inside.replace(false) || window.focused(cx).is_none();
            if let Some(opener) = opener.filter(|_| inside) {
                window.defer(cx, move |window, cx| window.focus(&opener, cx));
            }
        }
        let user = self.on_open_change;
        let request: OpenChange = Rc::new(move |next: &bool, window, cx| {
            internal.update(cx, |open, _| *open = *next);
            if let Some(user) = &user {
                user(next, window, cx);
            }
            window.refresh();
        });

        let size = self
            .button
            .as_ref()
            .map_or(ElementSize::Md, Button::element_size);
        let label = self.button.as_ref().map_or_else(
            || translate(cx, "@astryx.dropdownMenu.label", &[]),
            |button| button.label().clone(),
        );
        let trigger = match self.trigger {
            Some(trigger) => trigger,
            None => {
                let button = self
                    .button
                    .unwrap_or_else(|| Button::new(named("button"), label.clone()));
                let chevron = self.has_chevron && !button.is_icon_only();
                let icons = &cx.theme().astryx().icons;
                let rem = f32::from(window.rem_size());
                button
                    .selected(open)
                    .when(chevron, |button| {
                        button.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(px(rem))
                                .child(current_color_icon(Glyph::ChevronDown.of(icons), rem, 0.0)),
                        )
                    })
                    .into_any_element()
            }
        };

        // The trigger's width from the last frame, the menu's least width.
        let trigger_width = window.use_keyed_state(named("trigger-width"), cx, |_, _| px(0.0));
        let measure = trigger_width.clone();
        let min_width = *trigger_width.read(cx);
        let t = cx.tokens();
        let gap = t.space.s1;
        if !open {
            entrance(id.clone(), false, gap, window, cx);
        }
        let toward = toward(self.placement, cx);
        let keys = {
            let (state, request) = (state.clone(), request.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let keystroke = &event.keystroke;
                if event.is_held || keystroke.modifiers.modified() {
                    return;
                }
                match keystroke.key.as_str() {
                    "down" | "up" if !open => {
                        let edge = if keystroke.key == "down" {
                            Edge::First
                        } else {
                            Edge::Last
                        };
                        state.pending.set(Some(edge));
                        request(&true, window, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }
        };
        // Enter and Space reach `gpui-base`'s trigger as `Confirm`, which
        // runs before key listeners; this sees it first, on the way down.
        let confirm = {
            let state = state.clone();
            move |_: &Confirm, _: &mut Window, _: &mut App| state.pending.set(Some(Edge::First))
        };
        let pointer = {
            let state = state.clone();
            move |_: &gpui::MouseDownEvent, _: &mut Window, _: &mut App| state.pending.set(None)
        };
        let shown = state.clone();
        let (menu_width, max_height) = (self.menu_width, self.menu_max_height);
        let entries = self.entries;
        let menu_id = id.clone();

        gpui::base::Popover::new(id.clone())
            .anchor(anchor(self.placement, self.alignment))
            .offset(px(gap))
            .open(open)
            .on_open_change({
                let request = request.clone();
                move |next, window, cx| request(next, window, cx)
            })
            .trigger_with(move |open, _, _| {
                if !open {
                    shown.shown.set(false);
                }
                div()
                    .relative()
                    .flex()
                    .capture_key_down(keys)
                    .capture_action(confirm)
                    .capture_any_mouse_down(pointer)
                    .child(trigger)
                    .child(
                        canvas(
                            move |bounds, _, cx| {
                                measure.update(cx, |width, _| *width = bounds.size.width);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .into_any_element()
            })
            .content(move |_, window, cx| {
                let opening = !state.shown.replace(true);
                let named =
                    |name: &str| ElementId::NamedChild(Arc::new(menu_id.clone()), name.into());
                let menu_focus = window
                    .use_keyed_state(named("menu"), cx, |_, cx| cx.focus_handle().tab_stop(false))
                    .read(cx)
                    .clone();
                let mut build = Build {
                    menu: menu_id.clone(),
                    size,
                    request: request.clone(),
                    stops: Vec::new(),
                    rows: 0,
                    groups: 0,
                };
                let body: Vec<AnyElement> = entries
                    .into_iter()
                    .map(|entry| build.entry(entry, window, cx))
                    .collect();
                let stops = Rc::new(build.stops);
                state.inside.set(menu_focus.contains_focused(window, cx));
                if opening {
                    let target = match state.pending.take() {
                        Some(Edge::First) => stops.first().map(|stop| stop.focus.clone()),
                        Some(Edge::Last) => stops.last().map(|stop| stop.focus.clone()),
                        None => None,
                    }
                    .unwrap_or_else(|| menu_focus.clone());
                    window.defer(cx, move |window, cx| window.focus(&target, cx));
                }
                let keys = {
                    let (stops, state) = (stops.clone(), state.clone());
                    move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                        search(&stops, &state, event, window, cx);
                    }
                };
                let step = |motion: Motion| {
                    let stops = stops.clone();
                    move |window: &mut Window, cx: &mut App| step(&stops, motion, window, cx)
                };
                let (next, previous, first, last) = (
                    step(Motion::Next),
                    step(Motion::Previous),
                    step(Motion::First),
                    step(Motion::Last),
                );

                let entering = entrance(menu_id.clone(), true, gap, window, cx);
                let t = cx.tokens();
                let radius = t.radius.container;
                let viewport = window.viewport_size();
                // Astryx keeps a layer `--spacing-4` from the viewport edges.
                let room = viewport.width - px(2.0 * t.space.s4);
                let max_height = max_height
                    .unwrap_or(px(MAX_HEIGHT))
                    .min(viewport.height - px(2.0 * t.space.s4));
                let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
                    .into_iter()
                    .partition(|shadow| shadow.inset);
                let menu = div()
                    .id(named("rows"))
                    .track_focus(&menu_focus)
                    .role(Role::Menu)
                    .aria_label(label.clone())
                    .key_context(CONTEXT)
                    .on_action(move |_: &SelectDown, window, cx| next(window, cx))
                    .on_action(move |_: &SelectUp, window, cx| previous(window, cx))
                    .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
                    .on_action(move |_: &SelectLast, window, cx| last(window, cx))
                    .on_key_down(keys)
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s0_5))
                    .p(px(t.space.s1))
                    .max_h(max_height)
                    .overflow_y_scroll()
                    .children(body);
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
                    .min_w(menu_width.unwrap_or(min_width).min(room))
                    .when(!outset.is_empty(), |this| {
                        this.child(drop_shadows(outset, [radius; 4], 0.0))
                    })
                    // Before the rows, so the shadow paints under them.
                    .when(!inset.is_empty(), |this| {
                        this.child(padding_box(0.0, [radius; 4]).shadow(inset))
                    })
                    .child(fade::publish_backdrop(t.color.background_popover, menu, cx));
                // Themes recolor text in the menu (`astryx-dropdown-menu`).
                let props = [("presentation", "popover")];
                scope(
                    scoped_tokens(t, Component::DropdownMenu, &props, cx),
                    surface,
                )
            })
    }
}

/// Where an arrow, Home or End moves focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Next,
    Previous,
    First,
    Last,
}

/// Moves focus between `stops`, as Astryx's `useInternalListFocus`: the
/// arrows wrap around, and from the menu itself go to the first or last row.
fn step(stops: &[RowStop], motion: Motion, window: &mut Window, cx: &mut App) {
    let count = stops.len();
    if count == 0 {
        return;
    }
    let current = stops.iter().position(|stop| stop.focus.is_focused(window));
    let target = match motion {
        Motion::Next => current.map_or(0, |i| (i + 1) % count),
        Motion::Previous => current.map_or(count - 1, |i| (i + count - 1) % count),
        Motion::First => 0,
        Motion::Last => count - 1,
    };
    window.focus(&stops[target].focus, cx);
}

/// Moves focus to a row by a printable character typed in the menu.
fn search(
    stops: &[RowStop],
    state: &MenuState,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let keystroke = &event.keystroke;
    let modifiers = &keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
        return;
    }
    let current = stops.iter().position(|stop| stop.focus.is_focused(window));
    // What the key types, or a printable key's own name where the platform
    // reports no text for it.
    let target = keystroke
        .key_char
        .as_deref()
        .or(Some(keystroke.key.as_str()))
        .filter(|typed| typed.chars().count() == 1 && !typed.trim().is_empty())
        .and_then(|typed| typeahead(stops, current, state, typed));
    if let Some(target) = target {
        window.focus(&stops[target].focus, cx);
        cx.stop_propagation();
    }
}

/// The next row whose label starts with what was typed lately, searching
/// on from the focused row. Typing one character again moves through the
/// rows starting with it.
fn typeahead(
    stops: &[RowStop],
    current: Option<usize>,
    state: &MenuState,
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
    let count = stops.len();
    // A fresh or repeated character moves past the focused row; a longer
    // search may still match it.
    let start = current.map_or(0, |i| if repeated { i + 1 } else { i });
    (0..count)
        .map(|offset| (start + offset) % count)
        .find(|&i| {
            let label = &stops[i].label;
            label.starts_with(query) || (repeated && label.starts_with(first))
        })
}

/// Builds the rows, numbering them and collecting their focus handles.
struct Build {
    menu: ElementId,
    size: ElementSize,
    request: OpenChange,
    stops: Vec<RowStop>,
    rows: usize,
    groups: usize,
}

impl Build {
    fn group_id(&mut self) -> ElementId {
        self.groups += 1;
        ElementId::NamedChild(
            Arc::new(self.menu.clone()),
            format!("group-{}", self.groups).into(),
        )
    }

    fn entry(&mut self, entry: DropdownMenuEntry, window: &mut Window, cx: &mut App) -> AnyElement {
        match entry {
            DropdownMenuEntry::Item(item) => {
                let destructive = item.variant == DropdownMenuItemVariant::Destructive;
                let (on_click, href) = (item.on_click, item.href);
                let activate: ClickHandler = Rc::new(move |event, window, cx| {
                    if let Some(on_click) = &on_click {
                        on_click(event, window, cx);
                    }
                    if let Some(href) = &href {
                        cx.open_url(href);
                    }
                });
                self.row(
                    RowContent {
                        kind: RowKind::Item,
                        label: item.label,
                        description: item.description,
                        icon: item.icon,
                        end: item.end_content,
                        disabled: item.disabled,
                        destructive,
                    },
                    activate,
                    item.close_on_select,
                    window,
                    cx,
                )
            }
            DropdownMenuEntry::Checkbox(item) => {
                let (checked, on_change) = (item.checked, item.on_change);
                let activate: ClickHandler = Rc::new(move |_, window, cx| {
                    if let Some(on_change) = &on_change {
                        on_change(&!checked, window, cx);
                    }
                });
                self.row(
                    RowContent {
                        kind: RowKind::Checkbox(checked),
                        label: item.label,
                        description: item.description,
                        icon: item.icon,
                        end: item.end_content,
                        disabled: item.disabled,
                        destructive: false,
                    },
                    activate,
                    item.close_on_select,
                    window,
                    cx,
                )
            }
            DropdownMenuEntry::Radio(group) => {
                let t = cx.tokens();
                let rows: Vec<AnyElement> = group
                    .items
                    .into_iter()
                    .map(|item| {
                        let checked = group.value.as_ref() == Some(&item.value);
                        let (on_change, value) = (group.on_change.clone(), item.value);
                        let activate: ClickHandler = Rc::new(move |_, window, cx| {
                            if let Some(on_change) = &on_change {
                                on_change(&value, window, cx);
                            }
                        });
                        self.row(
                            RowContent {
                                kind: RowKind::Radio(checked),
                                label: item.label,
                                description: item.description,
                                icon: item.icon,
                                end: item.end_content,
                                disabled: item.disabled,
                                destructive: false,
                            },
                            activate,
                            group.close_on_select,
                            window,
                            cx,
                        )
                    })
                    .collect();
                div()
                    .id(self.group_id())
                    .role(Role::RadioGroup)
                    .aria_label(group.label)
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s0_5))
                    .children(rows)
                    .into_any_element()
            }
            DropdownMenuEntry::Group(group) => {
                let rows: Vec<AnyElement> = group
                    .entries
                    .into_iter()
                    .map(|entry| self.entry(entry, window, cx))
                    .collect();
                div()
                    .id(self.group_id())
                    .role(Role::Group)
                    .when_some(group.title.clone(), |this, title| this.aria_label(title))
                    .flex()
                    .flex_col()
                    .when_some(group.title, |this, title| this.child(MenuHeading { title }))
                    .children(rows)
                    .into_any_element()
            }
            DropdownMenuEntry::Divider => MenuDivider.into_any_element(),
        }
    }

    fn row(
        &mut self,
        content: RowContent,
        activate: ClickHandler,
        close: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let id = ElementId::NamedChild(
            Arc::new(self.menu.clone()),
            format!("row-{}", self.rows).into(),
        );
        self.rows += 1;
        let focus = ControlFocus::new(&id, content.disabled, window, cx);
        if !content.disabled {
            self.stops.push(RowStop {
                focus: focus.handle.clone(),
                label: content.label.to_lowercase(),
            });
        }
        let request = self.request.clone();
        MenuRow {
            id,
            focus,
            size: self.size,
            content,
            on_click: Rc::new(move |event, window, cx| {
                activate(event, window, cx);
                if close {
                    request(&false, window, cx);
                }
            }),
        }
        .into_any_element()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowKind {
    Item,
    Checkbox(bool),
    Radio(bool),
}

struct RowContent {
    kind: RowKind,
    label: SharedString,
    description: Option<SharedString>,
    icon: Option<AnyElement>,
    end: Option<AnyElement>,
    disabled: bool,
    destructive: bool,
}

/// One row, drawn as it renders so it reads the menu's scoped tokens.
#[derive(IntoElement)]
struct MenuRow {
    id: ElementId,
    focus: ControlFocus,
    size: ElementSize,
    content: RowContent,
    on_click: ClickHandler,
}

impl RenderOnce for MenuRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            focus,
            size,
            content,
            on_click,
        } = self;
        let RowContent {
            kind,
            label,
            description,
            icon,
            end,
            disabled,
            destructive,
        } = content;
        let base = cx.tokens();
        let mut props = vec![("size", size.astryx_name())];
        if destructive {
            props.push(("variant", "destructive"));
        }
        let t = scoped_tokens(base, Component::DropdownMenuItem, &props, cx).unwrap_or(base);
        let c = &t.color;
        // `menuRowCorners`: the menu's radius less its padding.
        let corner = (t.radius.container - t.space.s1).max(0.0);
        // `DropdownMenuItem`'s block padding by size; checkbox and radio rows
        // keep `Item`'s balanced `--spacing-2` at every size.
        let block = match (kind, size) {
            (RowKind::Item, ElementSize::Sm) => t.space.s1,
            (RowKind::Item, ElementSize::Md) => t.space.s1_5,
            _ => t.space.s2,
        };
        let (primary, secondary) = if destructive {
            (c.text_error, c.text_error)
        } else {
            (c.text_primary, c.text_secondary)
        };
        let handle = focus.handle;
        let focused = !disabled && handle.is_focused(window);
        let ring = ControlFocus {
            visible: !disabled && is_focus_visible(&handle, window),
            handle: handle.clone(),
        };
        let group = hover_group("dropdown-menu-row", &id);
        // Astryx fades a disabled row to half as a whole, and Item fades its
        // label and end content to half again inside it; the indicator fades
        // itself as a disabled control, inside the row. GPUI fades each
        // element on its own, so each part takes its combined opacity: the
        // indicator, whose fill would show through its faded border, paints
        // its faded look itself.
        let fade = disabled.then(|| Fade::new(0.25, cx));
        let indicator_size = if size == ElementSize::Sm {
            ControlSize::Sm
        } else {
            ControlSize::Md
        };
        let marker = match kind {
            RowKind::Item => None,
            RowKind::Checkbox(checked) => {
                let state = if checked {
                    CheckboxState::Checked
                } else {
                    CheckboxState::Unchecked
                };
                Some(
                    checkbox::indicator(
                        indicator_size,
                        state,
                        disabled,
                        fade,
                        None,
                        group.clone(),
                        cx,
                    )
                    .into_any_element(),
                )
            }
            RowKind::Radio(checked) => {
                let mut props = vec![("size", indicator_size.astryx_name())];
                if checked {
                    props.push(("checked", "checked"));
                }
                if disabled {
                    props.push(("disabled", "disabled"));
                }
                let radio_t = scoped_tokens(base, Component::DropdownMenuRadio, &props, cx);
                Some(scope(
                    radio_t,
                    radio::indicator(
                        indicator_size,
                        checked,
                        disabled,
                        fade,
                        None,
                        group.clone(),
                        cx,
                    ),
                ))
            }
        };
        let role = match kind {
            RowKind::Item => Role::MenuItem,
            RowKind::Checkbox(_) => Role::MenuItemCheckBox,
            RowKind::Radio(_) => Role::MenuItemRadio,
        };
        let rem = f32::from(window.rem_size());
        let row_fade = |element: gpui::Div| element.when(disabled, |this| this.opacity(0.5));
        let dim = |element: gpui::Div| element.when(disabled, |this| this.opacity(0.25));
        let pressed = c.overlay_pressed.hsla();

        div().group(group).w_full().child(
            gpui::base::Button::new(id)
                .role(role)
                .track_focus(&handle)
                .disabled(disabled)
                .accessibility_label(label.clone())
                .relative()
                .w_full()
                .flex_row()
                .justify_start()
                .items_center()
                .gap(px(t.space.s2))
                .px(px(t.space.s2))
                .py(px(block))
                .rounded(px(corner))
                .font_stack(cx.theme().body_font())
                .font_weight(FontWeight(t.font.weight.normal))
                .text_color(primary.hsla())
                .when(focused, |this| this.bg(c.overlay_hover.hsla()))
                .when(!disabled, |this| {
                    this.active(move |style| style.bg(pressed))
                        .on_mouse_move(move |_, window, cx| {
                            if !handle.is_focused(window) {
                                window.focus(&handle, cx);
                            }
                        })
                        .cursor_pointer()
                })
                .on_click(move |event, window, cx| on_click(event, window, cx))
                .children(marker)
                .when_some(icon, |this, icon| {
                    this.child(row_fade(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(rem))
                            .text_size(px(rem))
                            .text_color(secondary.hsla())
                            .child(icon),
                    ))
                })
                .child(dim(div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().type_style(&t.text.body).child(label))
                    .when_some(description, |this, description| {
                        this.child(
                            div()
                                .type_style(&t.text.supporting)
                                .text_color(secondary.hsla())
                                .child(description),
                        )
                    })))
                .when_some(end, |this, end| {
                    this.child(dim(div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .ml_auto()
                        .child(end)))
                })
                .children(ring.inset_ring(t, t.focus.outline_color, corner)),
        )
    }
}

/// A group's heading (`dropdown-menu-section-heading`).
#[derive(IntoElement)]
struct MenuHeading {
    title: SharedString,
}

impl RenderOnce for MenuHeading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let t = scoped_tokens(base, Component::DropdownMenuSectionHeading, &[], cx).unwrap_or(base);
        div()
            .py(px(t.space.s1))
            .px(px(t.space.s2))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.supporting)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_secondary.hsla())
            .child(self.title)
    }
}

/// A divider with `--spacing-1` above and below (`dropdown-menu-divider`).
#[derive(IntoElement)]
struct MenuDivider;

impl RenderOnce for MenuDivider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .my(px(cx.tokens().space.s1))
            .child(Divider::horizontal())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdown_menu_builder() {
        let menu = DropdownMenu::new("actions")
            .button(Button::new("button", "Actions"))
            .has_chevron(false)
            .open(true)
            .on_open_change(|_, _, _| {})
            .menu_width(px(220.0))
            .menu_max_height(px(160.0))
            .placement(PopoverPlacement::Above)
            .alignment(PopoverAlignment::End)
            .child(DropdownMenuItem::new("Edit"))
            .child(DropdownMenuDivider::new())
            .child(
                DropdownMenuGroup::new()
                    .title("Sort")
                    .child(DropdownMenuItem::new("Name")),
            )
            .child(DropdownMenuCheckboxItem::new("Owner").checked(true))
            .child(
                DropdownMenuRadioGroup::new("View")
                    .value("list")
                    .child(DropdownMenuRadioItem::new("list", "List")),
            );
        assert!(menu.button.is_some() && !menu.has_chevron);
        assert_eq!(menu.open, Some(true));
        assert!(menu.on_open_change.is_some());
        assert_eq!(menu.menu_width, Some(px(220.0)));
        assert_eq!(menu.menu_max_height, Some(px(160.0)));
        assert_eq!(menu.placement, PopoverPlacement::Above);
        assert_eq!(menu.alignment, PopoverAlignment::End);
        assert_eq!(menu.entries.len(), 5);
        assert!(matches!(menu.entries[1], DropdownMenuEntry::Divider));
    }

    #[test]
    fn row_builders_keep_astryx_defaults() {
        let item = DropdownMenuItem::new("Delete")
            .description("Moves it to the trash")
            .variant(DropdownMenuItemVariant::Destructive)
            .disabled(true)
            .href("https://example.com");
        assert!(item.close_on_select, "an action closes the menu");
        assert_eq!(item.variant, DropdownMenuItemVariant::Destructive);
        assert!(item.disabled && item.href.is_some() && item.description.is_some());
        let checkbox = DropdownMenuCheckboxItem::new("Owner").checked(true);
        assert!(!checkbox.close_on_select, "a toggle keeps the menu open");
        assert!(checkbox.checked);
        let radios = DropdownMenuRadioGroup::new("View").value("grid");
        assert!(radios.close_on_select, "a choice closes the menu");
        assert_eq!(radios.value.as_deref(), Some("grid"));
        assert!(DropdownMenuGroup::new().title("").title.is_none());
    }

    fn stops(labels: &[&str]) -> Vec<RowStop> {
        let cx = gpui::TestAppContext::single();
        labels
            .iter()
            .map(|label| RowStop {
                focus: cx.update(|cx| cx.focus_handle()),
                label: label.to_lowercase(),
            })
            .collect()
    }

    #[test]
    fn typeahead_finds_the_next_row_by_label() {
        let rows = stops(&["Archive", "Assign", "Block", "Archive all"]);
        let state = MenuState::default();
        assert_eq!(typeahead(&rows, None, &state, "a"), Some(0));
        // The same character again moves on to the next row starting with it.
        assert_eq!(typeahead(&rows, Some(0), &state, "a"), Some(1));
        let state = MenuState::default();
        assert_eq!(typeahead(&rows, Some(0), &state, "b"), Some(2));
        // A longer search may match the focused row and goes on from it.
        let state = MenuState::default();
        assert_eq!(typeahead(&rows, Some(1), &state, "a"), Some(3));
        assert_eq!(typeahead(&rows, Some(3), &state, "r"), Some(3));
        let state = MenuState::default();
        assert_eq!(typeahead(&rows, Some(0), &state, "z"), None);
    }
}
