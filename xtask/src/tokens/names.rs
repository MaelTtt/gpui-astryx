//! CSS token names to Rust names.

use super::Result;

/// Where one CSS token lives in `Tokens`: a path of snake_case fields.
pub(super) fn rust_path(token: &str) -> Result<Vec<String>> {
    let name = token.trim_start_matches("--");
    let snake = |s: &str| ident(&s.replace('-', "_"));
    let scaled = |s: &str| {
        let s = s.replace('-', "_");
        if s.starts_with(|c: char| c.is_ascii_digit()) {
            format!("s{s}")
        } else {
            ident(&s)
        }
    };
    let path = if let Some(rest) = name.strip_prefix("color-") {
        vec!["color".into(), snake(rest)]
    } else if let Some(rest) = name.strip_prefix("spacing-") {
        vec!["space".into(), format!("s{}", rest.replace('-', "_"))]
    } else if let Some(rest) = name.strip_prefix("radius-") {
        vec!["radius".into(), snake(rest)]
    } else if let Some(rest) = name.strip_prefix("size-element-") {
        vec!["size".into(), format!("element_{}", rest.replace('-', "_"))]
    } else if name == "border-width" {
        vec!["size".into(), "border_width".into()]
    } else if let Some(rest) = name.strip_prefix("focus-outline-") {
        vec![
            "focus".into(),
            format!("outline_{}", rest.replace('-', "_")),
        ]
    } else if let Some(rest) = name.strip_prefix("font-family-") {
        vec!["font".into(), "family".into(), snake(rest)]
    } else if let Some(rest) = name.strip_prefix("font-size-") {
        vec!["font".into(), "size".into(), scaled(rest)]
    } else if let Some(rest) = name.strip_prefix("font-weight-") {
        vec!["font".into(), "weight".into(), snake(rest)]
    } else if let Some(rest) = name.strip_prefix("text-") {
        let (style, part) = rest
            .rsplit_once('-')
            .ok_or_else(|| format!("{token} is not a type style token"))?;
        vec!["text".into(), snake(style), part.into()]
    } else if let Some(rest) = name.strip_prefix("shadow-") {
        vec!["shadow".into(), snake(rest)]
    } else if let Some(rest) = name.strip_prefix("duration-") {
        vec!["motion".into(), "duration".into(), snake(rest)]
    } else if let Some(rest) = name.strip_prefix("ease-") {
        vec!["motion".into(), "ease".into(), snake(rest)]
    } else {
        return Err(format!("{token} has no Rust home; extend `rust_path`"));
    };
    Ok(path)
}

const KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "yield",
];

fn ident(s: &str) -> String {
    if KEYWORDS.contains(&s) {
        format!("r#{s}")
    } else {
        s.to_string()
    }
}

pub(super) fn pascal(s: &str) -> String {
    s.trim_start_matches("r#")
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |c| {
                c.to_ascii_uppercase().to_string() + chars.as_str()
            })
        })
        .collect()
}

/// The static a theme is generated as: `DEFAULT` for core's own.
pub(super) fn theme_const(name: &str) -> String {
    if name == "astryx" {
        "DEFAULT".into()
    } else {
        name.replace('-', "_").to_ascii_uppercase()
    }
}
