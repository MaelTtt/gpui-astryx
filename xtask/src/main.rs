//! Repository automation: `cargo xtask <command>`.
//!
//! - `tokens [--check]`: generate `crates/astryx-tokens/src/generated.rs` from
//!   `crates/astryx-tokens/data/tokens.json`. `--check` fails when the
//!   committed file differs.
//! - `export-tokens [--check]`: re-run the Node exporter against the pinned
//!   Astryx packages in `tools/token-export`, then regenerate the Rust.

// A command-line tool reports on stdout.
#![allow(clippy::print_stdout)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use serde_json::Value;

type Result<T, E = String> = std::result::Result<T, E>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let check = args.iter().any(|a| a == "--check");
    let result = match args.first().map(String::as_str) {
        Some("tokens") => tokens(check),
        Some("export-tokens") => export_tokens(check).and_then(|()| tokens(check)),
        _ => Err("usage: cargo xtask <tokens|export-tokens> [--check]".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the repository root")
        .to_path_buf()
}

fn export_tokens(check: bool) -> Result<()> {
    let dir = repo_root().join("tools/token-export");
    if !dir.join("node_modules").exists() {
        run(Command::new("pnpm")
            .args(["install", "--frozen-lockfile", "--ignore-scripts"])
            .current_dir(&dir))?;
    }
    let mut node = Command::new("node");
    node.arg("export.mjs").current_dir(&dir);
    if check {
        node.arg("--check");
    }
    run(&mut node)
}

fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .map_err(|e| format!("could not run {command:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command:?} failed with {status}"))
    }
}

fn tokens(check: bool) -> Result<()> {
    let root = repo_root();
    let input = root.join("crates/astryx-tokens/data/tokens.json");
    let output = root.join("crates/astryx-tokens/src/generated.rs");
    let json: Value = serde_json::from_str(
        &std::fs::read_to_string(&input).map_err(|e| format!("{}: {e}", input.display()))?,
    )
    .map_err(|e| format!("{}: {e}", input.display()))?;
    let source = rustfmt(&generate(&json)?)?;
    let current = std::fs::read_to_string(&output).unwrap_or_default();
    let relative = output.strip_prefix(&root).unwrap_or(&output).display();
    if check {
        if current != source {
            return Err(format!(
                "{relative} is out of date; run `cargo xtask tokens`"
            ));
        }
        println!("{relative} is up to date");
    } else if current != source {
        std::fs::write(&output, source).map_err(|e| format!("{relative}: {e}"))?;
        println!("wrote {relative}");
    } else {
        println!("{relative} is up to date");
    }
    Ok(())
}

fn rustfmt(source: &str) -> Result<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run rustfmt: {e}"))?;
    child
        .stdin
        .take()
        .expect("piped stdin")
        .write_all(source.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("rustfmt rejected the generated source".into());
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Token names to Rust paths
// ---------------------------------------------------------------------------

/// Where one CSS token lives in `Tokens`: a path of snake_case fields.
fn rust_path(token: &str) -> Result<Vec<String>> {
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

fn pascal(s: &str) -> String {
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

// ---------------------------------------------------------------------------
// The token tree
// ---------------------------------------------------------------------------

/// A struct of fields: either nested structs or typed leaves.
#[derive(Default)]
struct Node {
    children: BTreeMap<String, Node>,
    leaf: Option<Leaf>,
}

struct Leaf {
    token: String,
    kind: String,
}

impl Node {
    fn insert(&mut self, path: &[String], leaf: Leaf) -> Result<()> {
        let (head, rest) = path.split_first().expect("non-empty path");
        let child = self.children.entry(head.clone()).or_default();
        if rest.is_empty() {
            if child.leaf.is_some() || !child.children.is_empty() {
                return Err(format!("{} collides with another token", leaf.token));
            }
            child.leaf = Some(leaf);
            Ok(())
        } else {
            child.insert(rest, leaf)
        }
    }
}

const GROUP_DOCS: &[(&str, &str)] = &[
    ("color", "Color roles: `--color-*`."),
    ("space", "The spacing scale in pixels: `--spacing-*`."),
    ("radius", "Corner radii in pixels: `--radius-*`."),
    ("size", "Control heights and the border width in pixels."),
    ("focus", "The focus outline: `--focus-outline-*`."),
    (
        "font",
        "Font families and the size and weight scales: `--font-*`.",
    ),
    (
        "text",
        "Type styles, each a size, weight and line height: `--text-*`.",
    ),
    ("shadow", "Elevation and inset-ring shadows: `--shadow-*`."),
    (
        "motion",
        "Durations and easing curves: `--duration-*`, `--ease-*`.",
    ),
];

fn leaf_type(kind: &str) -> Result<&'static str> {
    Ok(match kind {
        "color" => "Color",
        "length" | "weight" | "leading" => "f32",
        "families" => "&'static [&'static str]",
        "shadow" => "&'static [ShadowLayer]",
        "duration" => "Duration",
        "easing" => "CubicBezier",
        other => return Err(format!("unknown token kind {other}")),
    })
}

/// The struct name for a node at `path`. Type styles share `TypeStyle`.
fn struct_name(path: &[String]) -> String {
    match path {
        [group] => format!("{}Tokens", pascal(group)),
        [group, _style] if group == "text" => "TypeStyle".into(),
        [group, sub] => format!("{}{}Tokens", pascal(group), pascal(sub)),
        _ => unreachable!("tokens nest at most three deep"),
    }
}

fn is_type_style(node: &Node) -> bool {
    let keys: Vec<&str> = node.children.keys().map(String::as_str).collect();
    keys == ["leading", "size", "weight"]
}

fn render_structs(node: &Node, path: &mut Vec<String>, out: &mut String) -> Result<()> {
    for (name, child) in &node.children {
        if child.leaf.is_none() {
            path.push(name.clone());
            render_structs(child, path, out)?;
            path.pop();
        }
    }
    if path.is_empty() || (path.len() == 2 && path[0] == "text") {
        return Ok(());
    }
    let doc = GROUP_DOCS
        .iter()
        .find(|(g, _)| path.len() == 1 && *g == path[0])
        .map_or_else(
            || format!("`{}` tokens.", path.join(".")),
            |(_, d)| (*d).to_string(),
        );
    writeln!(out, "/// {doc}").unwrap();
    writeln!(out, "#[derive(Clone, Copy, Debug, PartialEq)]").unwrap();
    writeln!(out, "pub struct {} {{", struct_name(path)).unwrap();
    for (name, child) in &node.children {
        if let Some(leaf) = &child.leaf {
            writeln!(out, "    /// `{}`", leaf.token).unwrap();
            writeln!(out, "    pub {name}: {},", leaf_type(&leaf.kind)?).unwrap();
        } else {
            path.push(name.clone());
            let ty = struct_name(path);
            path.pop();
            writeln!(out, "    pub {name}: {ty},").unwrap();
        }
    }
    writeln!(out, "}}\n").unwrap();
    Ok(())
}

fn render_tokens_struct(root: &Node, out: &mut String) {
    out.push_str("/// Every Astryx token of one theme in one mode, as typed fields.\n");
    out.push_str("#[derive(Clone, Copy, Debug, PartialEq)]\npub struct Tokens {\n");
    for name in root.children.keys() {
        let doc = GROUP_DOCS
            .iter()
            .find(|(g, _)| g == name)
            .map_or("", |(_, d)| d);
        writeln!(out, "    /// {doc}").unwrap();
        writeln!(
            out,
            "    pub {name}: {},",
            struct_name(std::slice::from_ref(name))
        )
        .unwrap();
    }
    out.push_str("}\n\n");
}

// ---------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------

fn float(v: &Value) -> Result<String> {
    let n = v.as_f64().ok_or_else(|| format!("{v} is not a number"))?;
    // f32 has about seven significant digits; more would be noise.
    let n = n as f32;
    let s = format!("{n:?}");
    Ok(if s.contains('.') || s.contains('e') {
        s
    } else {
        format!("{s}.0")
    })
}

fn color(v: &Value) -> Result<String> {
    let hex = v
        .as_str()
        .and_then(|s| s.strip_prefix('#'))
        .filter(|h| h.len() == 8)
        .ok_or_else(|| format!("{v} is not #RRGGBBAA"))?;
    Ok(format!("Color::rgba(0x{})", hex.to_ascii_uppercase()))
}

fn value(kind: &str, v: &Value) -> Result<String> {
    Ok(match kind {
        "color" => color(v)?,
        "length" | "weight" | "leading" => float(v)?,
        "families" => {
            let names: Vec<String> = v
                .as_array()
                .ok_or("families is not a list")?
                .iter()
                .map(|n| format!("{:?}", n.as_str().unwrap_or_default()))
                .collect();
            format!("&[{}]", names.join(", "))
        }
        "shadow" => {
            let mut layers = Vec::new();
            for l in v.as_array().ok_or("shadow is not a list")? {
                layers.push(format!(
                    "ShadowLayer {{ x: {}, y: {}, blur: {}, spread: {}, inset: {}, color: {} }}",
                    float(&l["x"])?,
                    float(&l["y"])?,
                    float(&l["blur"])?,
                    float(&l["spread"])?,
                    l["isInset"].as_bool().unwrap_or(false),
                    color(&l["color"])?,
                ));
            }
            format!("&[{}]", layers.join(", "))
        }
        "duration" => {
            let ms = v.as_f64().ok_or("duration is not a number")?;
            if ms.fract() == 0.0 && ms >= 0.0 {
                format!("Duration::from_millis({})", ms as u64)
            } else {
                format!("Duration::from_micros({})", (ms * 1000.0).round() as u64)
            }
        }
        "easing" => {
            let p = v.as_array().ok_or("easing is not a list")?;
            format!(
                "CubicBezier {{ x1: {}, y1: {}, x2: {}, y2: {} }}",
                float(&p[0])?,
                float(&p[1])?,
                float(&p[2])?,
                float(&p[3])?
            )
        }
        other => return Err(format!("unknown token kind {other}")),
    })
}

fn render_value(
    node: &Node,
    path: &mut Vec<String>,
    mode: &serde_json::Map<String, Value>,
    out: &mut String,
) -> Result<()> {
    let ty = if path.is_empty() {
        "Tokens".to_string()
    } else if is_type_style(node) && path.len() == 2 && path[0] == "text" {
        "TypeStyle".to_string()
    } else {
        struct_name(path)
    };
    writeln!(out, "{ty} {{").unwrap();
    for (name, child) in &node.children {
        write!(out, "{name}: ").unwrap();
        if let Some(leaf) = &child.leaf {
            let entry = &mode[&leaf.token];
            writeln!(out, "{},", value(&leaf.kind, &entry["value"])?).unwrap();
        } else {
            path.push(name.clone());
            render_value(child, path, mode, out)?;
            path.pop();
            out.push_str(",\n");
        }
    }
    out.push('}');
    Ok(())
}

fn theme_const(name: &str) -> String {
    if name == "astryx" {
        "DEFAULT".into()
    } else {
        name.replace('-', "_").to_ascii_uppercase()
    }
}

fn generate(json: &Value) -> Result<String> {
    let themes = json["themes"].as_array().ok_or("no themes")?;
    let reference = themes[0]["light"].as_object().ok_or("no light tokens")?;
    let mut root = Node::default();
    for (token, entry) in reference {
        let kind = entry["kind"].as_str().ok_or("no kind")?.to_string();
        root.insert(
            &rust_path(token)?,
            Leaf {
                token: token.clone(),
                kind,
            },
        )?;
    }
    for style in root.children["text"].children.values() {
        if !is_type_style(style) {
            return Err("every type style needs a size, weight and leading".into());
        }
    }

    let mut out = String::new();
    out.push_str(&format!(
        "// @generated by `cargo xtask tokens` from data/tokens.json (Astryx {}).\n\
         // Do not edit. Run `cargo xtask export-tokens` after an Astryx version bump.\n\n\
         use core::time::Duration;\n\n\
         use crate::{{Color, CubicBezier, ShadowLayer, Theme, TypeStyle}};\n\n",
        json["astryx"].as_str().unwrap_or("?")
    ));
    writeln!(
        out,
        "/// The `@astryxdesign/core` version these tokens were resolved from.\n\
         pub const ASTRYX_VERSION: &str = {:?};\n",
        json["astryx"].as_str().unwrap_or("?")
    )
    .unwrap();
    render_tokens_struct(&root, &mut out);
    render_structs(&root, &mut Vec::new(), &mut out)?;

    let mut names = Vec::new();
    for theme in themes {
        let name = theme["name"].as_str().ok_or("theme without a name")?;
        let package = theme["package"].as_str().unwrap_or_default();
        let version = theme["version"].as_str().unwrap_or_default();
        let ident = theme_const(name);
        writeln!(
            out,
            "/// The `{name}` theme from `{package}` {version}, in light and dark."
        )
        .unwrap();
        writeln!(
            out,
            "pub static {ident}: Theme = Theme {{ name: {name:?}, package: {package:?}, version: {version:?},"
        )
        .unwrap();
        for mode in ["light", "dark"] {
            let tokens = theme[mode]
                .as_object()
                .ok_or_else(|| format!("{name} has no {mode} tokens"))?;
            if tokens.len() != reference.len() {
                return Err(format!("{name} {mode} has a different token set"));
            }
            write!(out, "{mode}: ").unwrap();
            render_value(&root, &mut Vec::new(), tokens, &mut out)?;
            out.push_str(",\n");
        }
        out.push_str("};\n\n");
        names.push(ident);
    }
    writeln!(
        out,
        "/// Every bundled theme: core's default first, then the published theme packages.\n\
         pub static ALL: &[&Theme] = &[{}];",
        names
            .iter()
            .map(|n| format!("&{n}"))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();
    Ok(out)
}
