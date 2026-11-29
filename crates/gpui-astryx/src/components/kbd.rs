use gpui::{
    App, IntoElement, ParentElement as _, Refineable as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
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
#[derive(IntoElement)]
pub struct Kbd {
    keys: SharedString,
    style: StyleRefinement,
}

impl Kbd {
    pub fn new(keys: impl Into<SharedString>) -> Self {
        Self {
            keys: keys.into(),
            style: StyleRefinement::default(),
        }
    }
}

impl Styled for Kbd {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a key cap shows for `key`, one key of a shortcut string. Mirrors
/// Astryx's `getKeyDisplay` and its English catalog.
fn key_text(key: &str, apple: bool) -> String {
    let key = key.trim().to_lowercase();
    let key = match key.as_str() {
        "esc" => "escape",
        "return" => "enter",
        other => other,
    };
    let text = match (key, apple) {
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

impl RenderOnce for Kbd {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let t = cx.tokens();
        let c = &t.color;
        let supporting = t.text.supporting;
        let weight = t.font.weight.medium;
        let apple = cfg!(target_os = "macos");
        let style = self.style;
        div()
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
        let kbd = Kbd::new("mod+k");
        assert_eq!(kbd.keys.as_ref(), "mod+k");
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
