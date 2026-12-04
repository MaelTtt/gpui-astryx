//! Built-in text in the app's language, as Astryx's translator gives it.
//!
//! Astryx names every string a component shows or announces with a message
//! key (`@astryx.banner.expand`) and ships its English as ICU MessageFormat
//! patterns. Components here look their text up with [`translate`]: the
//! app's translator, set with [`set_translator`], answers first, and
//! Astryx's English, formatted with English plural and number rules, fills
//! in what it does not know.
//!
//! ```no_run
//! # use gpui_astryx::{App, i18n};
//! # fn setup(cx: &mut App) {
//! i18n::set_translator(cx, |message, _| match message.key {
//!     "@astryx.banner.expand" => Some("Développer".into()),
//!     "@astryx.banner.collapse" => Some("Réduire".into()),
//!     _ => None,
//! });
//! # }
//! ```

use std::rc::Rc;

use gpui::{App, Global, SharedString};

/// A value a message formats: text, or a number that plural and `number`
/// arguments read.
#[derive(Clone, Debug, PartialEq)]
pub enum MessageArg {
    Text(SharedString),
    Number(f64),
}

impl From<&str> for MessageArg {
    fn from(text: &str) -> Self {
        Self::Text(SharedString::from(text.to_owned()))
    }
}

impl From<SharedString> for MessageArg {
    fn from(text: SharedString) -> Self {
        Self::Text(text)
    }
}

impl From<String> for MessageArg {
    fn from(text: String) -> Self {
        Self::Text(text.into())
    }
}

macro_rules! number_args {
    ($($ty:ty),*) => {$(
        impl From<$ty> for MessageArg {
            #[allow(clippy::cast_precision_loss, clippy::cast_lossless)]
            fn from(n: $ty) -> Self {
                Self::Number(n as f64)
            }
        }
    )*};
}

number_args!(i32, i64, u32, u64, usize, f32, f64);

/// A message a component asks for: Astryx's key and the values its pattern
/// names.
#[derive(Clone, Copy, Debug)]
pub struct Message<'a> {
    pub key: &'a str,
    pub args: &'a [(&'a str, MessageArg)],
}

impl Message<'_> {
    /// Astryx's English pattern for the key, in ICU MessageFormat, for the
    /// keys the ported components use.
    #[must_use]
    pub fn english_pattern(&self) -> Option<&'static str> {
        english_pattern(self.key)
    }

    /// The message in English, as Astryx's English fallback formats it; the
    /// key itself when Astryx ships no English for it.
    #[must_use]
    pub fn english(&self) -> SharedString {
        match self.english_pattern() {
            // Most messages are plain text, which needs no copy.
            Some(pattern) if !pattern.contains(['{', '\'']) => SharedString::new_static(pattern),
            Some(pattern) => format_english(pattern, self.args).into(),
            None => SharedString::from(self.key.to_owned()),
        }
    }
}

fn english_pattern(key: &str) -> Option<&'static str> {
    let messages = crate::tokens::ENGLISH_MESSAGES;
    messages
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| messages[i].1)
}

type TranslateFn = Rc<dyn Fn(&Message<'_>, &App) -> Option<SharedString>>;

struct Translator(TranslateFn);

impl Global for Translator {}

/// Sets the app's translator, which [`translate`] asks first for each
/// message, and redraws the windows. It returns the text for a key it
/// knows, formatted with the message's arguments, and `None` for one it does
/// not, which then shows in Astryx's English.
pub fn set_translator(
    cx: &mut App,
    translate: impl Fn(&Message<'_>, &App) -> Option<SharedString> + 'static,
) {
    cx.set_global(Translator(Rc::new(translate)));
    cx.refresh_windows();
}

/// The text for Astryx's message `key` with `args`: the app's translation
/// (see [`set_translator`]), or Astryx's English.
pub fn translate(cx: &App, key: &str, args: &[(&str, MessageArg)]) -> SharedString {
    let message = Message { key, args };
    cx.try_global::<Translator>()
        .map(|translator| translator.0.clone())
        .and_then(|translate| translate(&message, cx))
        .unwrap_or_else(|| message.english())
}

/// Formats an ICU MessageFormat `pattern` with English rules: `{name}`,
/// `{name, number}` with digit groups, `{name, plural, …}` and
/// `{name, selectordinal, …}` with English categories (`=n` first, `#` for
/// the number) and `{name, select, …}`. An argument the pattern names but
/// `args` lacks shows as its `{name}`.
fn format_english(pattern: &str, args: &[(&str, MessageArg)]) -> String {
    let mut out = String::new();
    write_pattern(pattern, args, None, &mut out);
    out
}

/// Writes `pattern`; `hash` is the number a plural branch's `#` shows.
fn write_pattern(pattern: &str, args: &[(&str, MessageArg)], hash: Option<f64>, out: &mut String) {
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\'' => i = quoted(&chars, i, hash.is_some(), out),
            '#' if hash.is_some() => {
                out.push_str(&english_number(hash.unwrap_or_default()));
                i += 1;
            }
            '{' => {
                let end = closing_brace(&chars, i);
                let inner: String = chars[i + 1..end].iter().collect();
                write_argument(&inner, args, out);
                i = end + 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
}

/// ICU's apostrophe rules from the `'` at `i`: `''` is an apostrophe, a
/// `'` before syntax (a brace, or `#` in a plural branch) quotes up to the
/// next lone `'`, and any other `'` is itself. Returns where to go on.
fn quoted(chars: &[char], i: usize, in_plural: bool, out: &mut String) -> usize {
    let starts_quote = match chars.get(i + 1) {
        Some('\'') => {
            out.push('\'');
            return i + 2;
        }
        Some('{' | '}') => true,
        Some('#') => in_plural,
        _ => false,
    };
    if !starts_quote {
        out.push('\'');
        return i + 1;
    }
    let mut j = i + 1;
    while j < chars.len() {
        if chars[j] == '\'' {
            if chars.get(j + 1) == Some(&'\'') {
                out.push('\'');
                j += 2;
                continue;
            }
            return j + 1;
        }
        out.push(chars[j]);
        j += 1;
    }
    j
}

/// The `}` closing the `{` at `open`, past nested arguments and quoted
/// text; the pattern's end when it is not closed.
fn closing_brace(chars: &[char], open: usize) -> usize {
    let mut depth = 0;
    let mut quoting = false;
    let mut i = open;
    while i < chars.len() {
        match chars[i] {
            '\'' if chars.get(i + 1) == Some(&'\'') => i += 1,
            '\'' if quoting || matches!(chars.get(i + 1), Some('{' | '}')) => quoting = !quoting,
            '{' if !quoting => depth += 1,
            '}' if !quoting => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    chars.len()
}

fn write_argument(inner: &str, args: &[(&str, MessageArg)], out: &mut String) {
    let (name, rest) = inner.split_once(',').unwrap_or((inner, ""));
    let name = name.trim();
    let Some(value) = args.iter().find(|(n, _)| *n == name).map(|(_, v)| v) else {
        out.push('{');
        out.push_str(name);
        out.push('}');
        return;
    };
    let (kind, style) = rest.split_once(',').unwrap_or((rest, ""));
    match (kind.trim(), value) {
        ("plural" | "selectordinal", MessageArg::Number(n)) => {
            let ordinal = kind.trim() == "selectordinal";
            let (offset, branches) = plural_offset(style);
            let n = n - offset;
            let category = if ordinal {
                english_ordinal(n)
            } else {
                english_plural(n)
            };
            let exact = format!("={}", english_digits(n + offset));
            let branches = branches_of(branches);
            let branch = branches
                .iter()
                .find(|(selector, _)| *selector == exact)
                .or_else(|| branches.iter().find(|(selector, _)| *selector == category))
                .or_else(|| branches.iter().find(|(selector, _)| *selector == "other"));
            if let Some((_, message)) = branch {
                write_pattern(message, args, Some(n), out);
            }
        }
        ("select", value) => {
            let text = match value {
                MessageArg::Text(text) => text.to_string(),
                MessageArg::Number(n) => english_digits(*n),
            };
            let branches = branches_of(style);
            let branch = branches
                .iter()
                .find(|(selector, _)| *selector == text)
                .or_else(|| branches.iter().find(|(selector, _)| *selector == "other"));
            if let Some((_, message)) = branch {
                write_pattern(message, args, None, out);
            }
        }
        (_, MessageArg::Number(n)) => out.push_str(&english_number(*n)),
        (_, MessageArg::Text(text)) => out.push_str(text),
    }
}

/// A plural's `offset:n` and the branches after it.
fn plural_offset(style: &str) -> (f64, &str) {
    let style = style.trim_start();
    if let Some(rest) = style.strip_prefix("offset:") {
        let rest = rest.trim_start();
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        return (rest[..end].parse().unwrap_or(0.0), &rest[end..]);
    }
    (0.0, style)
}

/// The `selector {message}` pairs of a plural or select.
fn branches_of(style: &str) -> Vec<(String, String)> {
    let chars: Vec<char> = style.chars().collect();
    let mut branches = Vec::new();
    let mut i = 0;
    loop {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '{' {
            i += 1;
        }
        let selector: String = chars[start..i].iter().collect();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if selector.is_empty() || chars.get(i) != Some(&'{') {
            return branches;
        }
        let end = closing_brace(&chars, i);
        branches.push((
            selector,
            chars[i + 1..end.min(chars.len())].iter().collect(),
        ));
        i = end + 1;
    }
}

/// English's cardinal categories: `one` for exactly 1, else `other`.
fn english_plural(n: f64) -> &'static str {
    if n == 1.0 { "one" } else { "other" }
}

/// English's ordinal categories (1st, 2nd, 3rd, 4th; 11th to 13th).
fn english_ordinal(n: f64) -> &'static str {
    if n.fract() != 0.0 {
        return "other";
    }
    let n = n.abs();
    match (n % 10.0, n % 100.0) {
        (1.0, r) if r != 11.0 => "one",
        (2.0, r) if r != 12.0 => "two",
        (3.0, r) if r != 13.0 => "few",
        _ => "other",
    }
}

/// `n` as `Intl.NumberFormat('en')` writes it: digit groups of three and at
/// most three decimals.
fn english_number(n: f64) -> String {
    let rounded = (n * 1000.0).round() / 1000.0;
    let digits = english_digits(rounded.abs());
    let (whole, fraction) = digits.split_once('.').unwrap_or((&digits, ""));
    let mut out = String::new();
    if rounded < 0.0 {
        out.push('-');
    }
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    if !fraction.is_empty() {
        out.push('.');
        out.push_str(fraction);
    }
    out
}

/// `n` without a trailing `.0`.
fn english_digits(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{n:.0}")
    } else {
        format!("{n}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english(key: &str, args: &[(&str, MessageArg)]) -> String {
        Message { key, args }.english().to_string()
    }

    #[test]
    fn english_messages_are_sorted_for_lookup() {
        let keys: Vec<_> = crate::tokens::ENGLISH_MESSAGES
            .iter()
            .map(|(k, _)| *k)
            .collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn formats_astryx_english() {
        assert_eq!(english("@astryx.banner.expand", &[]), "Expand");
        assert_eq!(
            english(
                "@astryx.banner.dismissTitled",
                &[
                    ("dismiss", "Dismiss".into()),
                    ("title", "Upload failed".into())
                ]
            ),
            "Dismiss Upload failed"
        );
        assert_eq!(
            english(
                "@astryx.textArea.counter",
                &[("count", 1234.into()), ("limit", 2000.into())]
            ),
            "1,234/2,000"
        );
        let remaining = |count: i32| {
            english(
                "@astryx.textArea.charactersRemaining",
                &[("count", count.into())],
            )
        };
        assert_eq!(remaining(1), "1 character remaining");
        assert_eq!(remaining(0), "0 characters remaining");
        assert_eq!(remaining(1500), "1,500 characters remaining");
        assert_eq!(english("@astryx.unknown", &[]), "@astryx.unknown");
    }

    #[test]
    fn follows_icu_syntax() {
        let n = |n: f64| [("n", MessageArg::Number(n))];
        let plural = "{n, plural, =0 {none} one {# item} other {# items}}";
        assert_eq!(format_english(plural, &n(0.0)), "none");
        assert_eq!(format_english(plural, &n(1.0)), "1 item");
        assert_eq!(format_english(plural, &n(2500.0)), "2,500 items");
        let offset =
            "{n, plural, offset:1 =0 {nobody} one {you and # other} other {you and # others}}";
        assert_eq!(format_english(offset, &n(2.0)), "you and 1 other");
        let ordinal = "{n, selectordinal, one {#st} two {#nd} few {#rd} other {#th}}";
        let ordinals: Vec<_> = [1.0, 2.0, 3.0, 4.0, 11.0, 12.0, 21.0, 113.0]
            .map(|v| format_english(ordinal, &n(v)))
            .into();
        assert_eq!(
            ordinals,
            ["1st", "2nd", "3rd", "4th", "11th", "12th", "21st", "113th"]
        );
        let select = "{who, select, me {You} other {{who}}} moved it";
        assert_eq!(
            format_english(select, &[("who", "me".into())]),
            "You moved it"
        );
        assert_eq!(
            format_english(select, &[("who", "Ann".into())]),
            "Ann moved it"
        );
        assert_eq!(
            format_english("Can't move '{label}' ''here''", &[]),
            "Can't move {label} 'here'"
        );
        assert_eq!(format_english("{n, number}", &n(0.12345)), "0.123");
        assert_eq!(format_english("{n}", &n(-1_234_567.0)), "-1,234,567");
        assert_eq!(format_english("{n}", &n(999.0)), "999");
        assert_eq!(format_english("Hi {name}", &[]), "Hi {name}");
    }

    #[gpui::test]
    fn the_apps_translator_comes_first(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            assert_eq!(translate(cx, "@astryx.banner.expand", &[]), "Expand");
            set_translator(cx, |message, _| {
                (message.key == "@astryx.banner.expand").then(|| "Développer".into())
            });
            assert_eq!(translate(cx, "@astryx.banner.expand", &[]), "Développer");
            assert_eq!(translate(cx, "@astryx.banner.collapse", &[]), "Collapse");
        });
    }
}
