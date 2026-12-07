use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Refineable as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    AstryxStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The border under a key, from Astryx's `Kbd.tsx`.
const KEY_BORDER_BOTTOM: f32 = 2.0;

/// A keyboard shortcut as Astryx's `Kbd`: one key cap per key of `keys`.
///
/// `keys` joins keys with `+`, as in Astryx: `"mod+k"`, `"shift+plus"`.
/// `mod`, `ctrl`, `alt`, `shift` and `meta` show the platform's modifier (⌘ ⌃ ⌥ ⇧ on
/// macOS, short text such as "Ctrl" elsewhere), `enter`, `backspace`, `tab`
/// and the arrows show a symbol, `escape` (or `esc`) shows "Esc", and `plus`
/// is a literal "+". Any other key shows in upper case.
///
/// Assistive technology reads the shortcut as words joined by " + "
/// ("Command + K", "Control + Shift + P"), as on Astryx web, in English.
#[derive(IntoElement)]
pub struct Kbd {
    id: Option<ElementId>,
    keys: SharedString,
    style: StyleRefinement,
}

impl Kbd {
    pub fn new(keys: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            keys: keys.into(),
            style: StyleRefinement::default(),
        }
    }

    /// The element id that carries the accessible name; by default one made
    /// from the keys. Set one when a parent holds two `Kbd`s with the same
    /// keys, so assistive technology sees both.
    #[must_use]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl Styled for Kbd {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// One key of a shortcut string, trimmed, lowercased and with Astryx's
/// aliases resolved.
fn normalized(key: &str) -> String {
    let key = key.trim().to_lowercase();
    match key.as_str() {
        "esc" => "escape".to_owned(),
        "return" => "enter".to_owned(),
        _ => key,
    }
}

/// What a key cap shows for `key`, one key of a shortcut string. Mirrors
/// Astryx's `getKeyDisplay` and its English catalog.
fn key_text(key: &str, apple: bool) -> String {
    let key = normalized(key);
    let text = match (key.as_str(), apple) {
        ("mod" | "meta", true) => "\u{2318}",
        ("ctrl", true) => "\u{2303}",
        ("alt", true) => "\u{2325}",
        ("shift", true) => "\u{21E7}",
        ("mod" | "ctrl", false) => "Ctrl",
        ("alt", false) => "Alt",
        ("shift", false) => "Shift",
        ("meta", false) => "Win",
        ("escape", _) => "Esc",
        ("enter", _) => "\u{21B5}",
        ("backspace", _) => "\u{232B}",
        ("tab", _) => "\u{21E5}",
        ("up", _) => "\u{2191}",
        ("down", _) => "\u{2193}",
        ("left", _) => "\u{2190}",
        ("right", _) => "\u{2192}",
        ("plus", _) => "+",
        (other, _) => return other.to_uppercase(),
    };
    text.to_owned()
}

/// How assistive technology names `key`: Astryx's `getKeyLabel` and its
/// English catalog. Other keys, `meta` included, are read upper-cased.
fn key_label(key: &str, apple: bool) -> String {
    let key = normalized(key);
    let label = match key.as_str() {
        "mod" if apple => "Command",
        "mod" | "ctrl" => "Control",
        "alt" => "Alt",
        "shift" => "Shift",
        "enter" => "Enter",
        "backspace" => "Backspace",
        "escape" => "Escape",
        "tab" => "Tab",
        "up" => "Up arrow",
        "down" => "Down arrow",
        "left" => "Left arrow",
        "right" => "Right arrow",
        "plus" => "Plus",
        other => return other.to_uppercase(),
    };
    label.to_owned()
}

/// The shortcut's accessible name: each key's label, joined as Astryx's
/// `{shortcut} + {key}` message joins them.
fn accessible_name(keys: &str, apple: bool) -> String {
    keys.split('+')
        .map(|key| key_label(key, apple))
        .collect::<Vec<_>>()
        .join(" + ")
}

impl RenderOnce for Kbd {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let t = cx.tokens();
        let c = &t.color;
        let supporting = t.text.supporting;
        let weight = t.font.weight.medium;
        let apple = cfg!(target_os = "macos");
        let style = self.style;
        let id = self
            .id
            .unwrap_or_else(|| ElementId::Name(format!("astryx-kbd-{}", self.keys).into()));
        div()
            .id(id)
            .role(Role::Image)
            .aria_label(accessible_name(&self.keys, apple))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t.space.s1))
            .children(self.keys.split('+').map(|key| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w(px(t.space.s5))
                    .h(px(t.space.s5))
                    // The theme height holds while one line fits; a taller
                    // line grows the key.
                    .min_h(px(supporting.line_height()))
                    .px(px(t.space.s1))
                    .rounded(px(t.radius.inner))
                    .bg(c.neutral.hsla())
                    .border_b(px(KEY_BORDER_BOTTOM))
                    .border_color(c.border_emphasized.hsla())
                    .text_color(c.text_primary.hsla())
                    .font_stack(theme.body_font())
                    .type_style(&astryx_tokens::TypeStyle {
                        weight,
                        ..supporting
                    })
                    .child(key_text(key, apple))
            }))
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kbd_builder() {
        let kbd = Kbd::new("mod+k").id("search-shortcut");
        assert_eq!(kbd.keys.as_ref(), "mod+k");
        assert_eq!(kbd.id, Some(ElementId::from("search-shortcut")));
    }

    #[test]
    fn accessible_name_spells_out_the_keys() {
        assert_eq!(accessible_name("mod+k", true), "Command + K");
        assert_eq!(accessible_name("mod+k", false), "Control + K");
        assert_eq!(accessible_name("ctrl+shift+P", true), "Control + Shift + P");
        assert_eq!(accessible_name("alt+esc", false), "Alt + Escape");
        assert_eq!(accessible_name("shift+plus", false), "Shift + Plus");
        assert_eq!(accessible_name("return", false), "Enter");
        assert_eq!(accessible_name("up+down", false), "Up arrow + Down arrow");
        assert_eq!(accessible_name("meta+tab", true), "META + Tab");
    }

    #[test]
    fn modifiers_follow_the_platform() {
        assert_eq!(key_text("mod", true), "\u{2318}");
        assert_eq!(key_text("mod", false), "Ctrl");
        assert_eq!(key_text("meta", true), "\u{2318}");
        assert_eq!(key_text("meta", false), "Win");
        assert_eq!(key_text("shift", true), "\u{21E7}");
        assert_eq!(key_text("Shift", false), "Shift");
        assert_eq!(key_text("alt", false), "Alt");
    }

    #[test]
    fn named_keys_show_symbols_and_aliases() {
        assert_eq!(key_text("esc", false), "Esc");
        assert_eq!(key_text("escape", true), "Esc");
        assert_eq!(key_text("return", false), "\u{21B5}");
        assert_eq!(key_text("enter", false), "\u{21B5}");
        assert_eq!(key_text("up", false), "\u{2191}");
        assert_eq!(key_text("plus", false), "+");
    }

    #[test]
    fn other_keys_are_upper_case_and_trimmed() {
        assert_eq!(key_text(" k ", false), "K");
        assert_eq!(key_text("f12", true), "F12");
    }
}
