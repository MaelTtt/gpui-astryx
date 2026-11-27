//! Repository automation: `cargo xtask <command>`.
//!
//! - `tokens [--check]`: generate `crates/astryx-tokens/src/generated.rs` from
//!   `crates/astryx-tokens/data/tokens.json`. `--check` fails when the
//!   committed file differs.
//! - `export-tokens [--check]`: re-run the Node exporter against the pinned
//!   Astryx packages in `tools/token-export`, then regenerate the Rust.
//! - `parity <Component|all> [--theme a,b] [--mode light,dark] [--case a,b]
//!   [--fresh]`: check that a component, or every component with cases,
//!   paints what Astryx web paints (see `parity/README.md`).
//! - `shot [--theme a,b] [--mode light,dark] [--size WxH]`: screenshots of
//!   the gallery in each theme and mode, rendered headless.
//! - `astryx [Component]`: what Astryx documents for a component (props,
//!   theme targets) and which props its parity cases exercise.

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
        Some("parity") => parity(&args[1..]),
        Some("shot") => shot(&args[1..]),
        Some("astryx") => astryx(&args[1..]),
        _ => Err("usage: cargo xtask <tokens|export-tokens> [--check] | parity <Component|all> | shot | astryx [Component]".into()),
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

/// `cargo xtask astryx <Component>`
///
/// What Astryx documents for a component (props with type and default, theme
/// targets, from `parity/contracts.json`) and which props its parity cases
/// exercise. A starting point for porting or extending a component.
fn astryx(args: &[String]) -> Result<()> {
    let root = repo_root();
    let contracts: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("parity/contracts.json"))
            .map_err(|e| format!("parity/contracts.json: {e}"))?,
    )
    .map_err(|e| format!("parity/contracts.json: {e}"))?;
    let components = contracts["components"]
        .as_object()
        .ok_or("parity/contracts.json has no components")?;
    let Some(query) = positional(args) else {
        let names: Vec<&str> = components.keys().map(String::as_str).collect();
        println!("{} Astryx components: {}", names.len(), names.join(", "));
        return Ok(());
    };
    let (name, contract) = components
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(query))
        .ok_or_else(|| format!("Astryx documents no component `{query}`"))?;

    let cases_path = root
        .join("parity/cases")
        .join(format!("{}.json", name.to_lowercase()));
    let mut exercised = BTreeMap::<String, usize>::new();
    let mut case_count = 0;
    if let Ok(text) = std::fs::read_to_string(&cases_path) {
        let cases: Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
        for case in cases["cases"].as_array().into_iter().flatten() {
            case_count += 1;
            for key in case["props"].as_object().into_iter().flat_map(|p| p.keys()) {
                *exercised.entry(key.clone()).or_default() += 1;
            }
        }
    }

    println!(
        "{name} (Astryx {}, packages/core/src/{})",
        contracts["astryx"].as_str().unwrap_or("?"),
        contract["source"].as_str().unwrap_or("?")
    );
    println!("\nprops:");
    for prop in contract["props"].as_array().into_iter().flatten() {
        let prop_name = prop["name"].as_str().unwrap_or("?");
        let mut line = format!("  {prop_name}: {}", prop["type"].as_str().unwrap_or("?"));
        if let Some(default) = prop["default"].as_str() {
            let _ = write!(line, " = {default}");
        }
        if prop["required"] == true {
            line.push_str(" (required)");
        }
        if let Some(cases) = exercised.get(prop_name) {
            let _ = write!(line, "  [{cases} cases]");
        }
        println!("{line}");
        if let Some(description) = prop["description"].as_str().filter(|d| !d.is_empty()) {
            println!("      {description}");
        }
    }
    let targets: Vec<String> = contract["themeTargets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let props: Vec<&str> = t["props"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let target = t["name"].as_str().unwrap_or("?");
            if props.is_empty() {
                target.to_owned()
            } else {
                format!("{target} ({})", props.join(", "))
            }
        })
        .collect();
    if !targets.is_empty() {
        println!("\ntheme targets: {}", targets.join(", "));
    }
    print_theme_reads(&root, contract)?;
    if case_count == 0 {
        println!("\nno parity cases yet ({})", cases_path.display());
    } else {
        println!(
            "\nparity: {case_count} cases in {}",
            cases_path
                .strip_prefix(&root)
                .unwrap_or(&cases_path)
                .display()
        );
    }
    Ok(())
}
/// What gpui-astryx reads of each theme target's rules, from
/// `parity/theme-reads.json` (kept current by the parity crate's
/// `every_theme_rule_is_read` test). Silent for unported components.
fn print_theme_reads(root: &Path, contract: &Value) -> Result<()> {
    let reads: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("parity/theme-reads.json"))
            .map_err(|e| format!("parity/theme-reads.json: {e}"))?,
    )
    .map_err(|e| format!("parity/theme-reads.json: {e}"))?;
    for target in contract["themeTargets"].as_array().into_iter().flatten() {
        let name = target["name"].as_str().unwrap_or("?");
        let Some(entry) = reads["targets"].get(name) else {
            continue;
        };
        let read: Vec<&str> = entry["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let read = if read.is_empty() {
            "nothing".to_owned()
        } else {
            read.join(", ")
        };
        println!("  {name} reads: {read}");
        for (property, reason) in entry["unread"].as_object().into_iter().flatten() {
            println!(
                "  {name} leaves {property} unread: {}",
                reason.as_str().unwrap_or("?")
            );
        }
    }
    Ok(())
}

/// Installs the Node tools' locked packages. Every run, not only when
/// `node_modules` is missing: after a lockfile change, packages left over
/// from the old one would produce results (and cached web captures keyed by
/// the new lockfile) that the lockfile does not describe. An up-to-date
/// install takes about a second.
fn install_node_tools(root: &Path) -> Result<()> {
    run(Command::new("pnpm")
        .args(["install", "--frozen-lockfile", "--ignore-scripts"])
        .current_dir(root.join("tools")))
}

fn export_tokens(check: bool) -> Result<()> {
    let root = repo_root();
    install_node_tools(&root)?;
    let dir = root.join("tools/token-export");
    let mut node = Command::new("node");
    node.arg("export.mjs").current_dir(&dir);
    if check {
        node.arg("--check");
    }
    run(&mut node)
}

/// `cargo xtask parity <Component|all> [--theme a,b] [--mode light,dark]
/// [--case a,b] [--fresh]`
///
/// Captures `parity/cases/<component>.json` with Astryx web in headless
/// Chrome, renders the same cases with gpui-astryx headless, and compares.
/// Exits non-zero unless every case matches. A web capture is reused while
/// nothing it depends on changed (see `web_key`); `--fresh` recaptures.
/// `--case` renders and compares only the named cases.
fn parity(args: &[String]) -> Result<()> {
    const USAGE: &str = "usage: cargo xtask parity <Component|all> [--theme a,b] [--mode light,dark] [--case a,b] [--fresh]";
    let root = repo_root();
    let component = positional(args).ok_or(USAGE)?;
    // One build up front: the runs below call the binary directly, so that
    // components can run side by side without contending for Cargo's lock.
    run(Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--package", "astryx-parity"])
        .current_dir(&root))?;
    install_node_tools(&root)?;
    if component != "all" {
        return parity_one(&root, component, args, 4, &mut |line| println!("{line}"));
    }
    let dir = root.join("parity/cases");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "json").then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    names.sort();
    // Each component is one Chrome and one GPUI process at a time; a few
    // side by side keep every core busy without starving any of them.
    let workers = std::thread::available_parallelism()
        .map_or(2, |n| (n.get() / 3).clamp(1, 4))
        .min(names.len());
    let queue = std::sync::Mutex::new(names.iter());
    let failed = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let Some(name) = queue.lock().expect("queue").next() else {
                        break;
                    };
                    let mut log = Vec::new();
                    let result = parity_one(&root, name, args, 2, &mut |line| log.push(line));
                    // A component's output stays together.
                    let mut out = std::io::stdout().lock();
                    for line in &log {
                        let _ = writeln!(out, "{line}");
                    }
                    if let Err(e) = result {
                        let _ = writeln!(out, "error: {e}");
                        failed.lock().expect("failed").push(name.clone());
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().expect("failed");
    failed.sort();
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("no parity for {}", failed.join(", ")))
    }
}

fn parity_one(
    root: &Path,
    component: &str,
    args: &[String],
    jobs: usize,
    log: &mut dyn FnMut(String),
) -> Result<()> {
    let name = component.to_lowercase();
    let cases = root.join("parity/cases").join(format!("{name}.json"));
    if !cases.exists() {
        return Err(format!("no cases at {}", cases.display()));
    }
    let themes: Vec<String> = match flag(args, "--theme") {
        Some(list) => list.split(',').map(str::to_owned).collect(),
        None => theme_names(root)?,
    };
    let modes: Vec<&str> = match flag(args, "--mode") {
        Some(list) => list.split(',').collect(),
        None => vec!["light", "dark"],
    };
    let combos: Vec<String> = themes
        .iter()
        .flat_map(|t| modes.iter().map(move |m| format!("{t}:{m}")))
        .collect();
    let out = root.join("target/parity").join(&name);
    let fresh = args.iter().any(|a| a == "--fresh");

    let combo_dir = |combo: &str| out.join(combo.replace(':', "-"));
    let mut stale = Vec::new();
    let mut keys = Vec::new();
    for combo in &combos {
        let key = web_key(root, &cases, combo)?;
        let dir = combo_dir(combo);
        let cached = std::fs::read_to_string(dir.join("web.key")).is_ok_and(|k| k == key)
            && dir.join("web.json").exists();
        if fresh || !cached {
            if dir.exists() {
                std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            stale.push(combo.clone());
            keys.push((dir, key));
        }
    }
    if stale.is_empty() {
        log(format!(
            "parity {component}: web captures are current; reusing them"
        ));
    } else {
        let output = Command::new("node")
            .arg(root.join("tools/parity-web/run.mjs"))
            .arg("--cases")
            .arg(&cases)
            .arg("--out")
            .arg(&out)
            .arg("--combos")
            .arg(stale.join(","))
            .arg("--jobs")
            .arg(jobs.to_string())
            .output()
            .map_err(|e| format!("could not run node: {e}"))?;
        log_output(&output, log);
        if !output.status.success() {
            return Err(format!("the web capture failed with {}", output.status));
        }
        for (dir, key) in keys {
            std::fs::write(dir.join("web.key"), key)
                .map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }

    let mut gpui = Command::new(parity_binary(root));
    gpui.arg(&cases)
        .arg(&out)
        .arg(combos.join(","))
        .current_dir(root);
    if let Some(list) = flag(args, "--case") {
        gpui.args(["--case", list]);
    }
    let output = gpui
        .output()
        .map_err(|e| format!("could not run astryx-parity: {e}"))?;
    log_output(&output, log);
    match output.status.code() {
        Some(0) => Ok(()),
        Some(1) => Err(format!("{component} does not match Astryx yet")),
        _ => Err(format!("astryx-parity failed with {}", output.status)),
    }
}

fn log_output(output: &std::process::Output, log: &mut dyn FnMut(String)) {
    for stream in [&output.stdout, &output.stderr] {
        for line in String::from_utf8_lossy(stream).lines() {
            log(line.to_owned());
        }
    }
}

fn parity_binary(root: &Path) -> PathBuf {
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    target
        .join("debug")
        .join(format!("astryx-parity{}", std::env::consts::EXE_SUFFIX))
}

/// What one web capture depends on: the cases, the capture code and its
/// locked packages (which pin Astryx and Chrome; `install_node_tools` keeps
/// what is installed to the lockfile), a `$CHROME` override and
/// the theme and mode. Fonts installed on the machine are not covered;
/// `--fresh` recaptures after a font change.
fn web_key(root: &Path, cases: &Path, combo: &str) -> Result<String> {
    // FNV-1a: stable across Rust versions, unlike `DefaultHasher`.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for b in bytes.iter().chain(&[0xff]) {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    let web = root.join("tools/parity-web");
    for path in [
        cases.to_path_buf(),
        web.join("run.mjs"),
        web.join("extract.js"),
        web.join("harness.jsx"),
        web.join("package.json"),
        root.join("tools/pnpm-workspace.yaml"),
        root.join("tools/pnpm-lock.yaml"),
    ] {
        feed(&std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
    }
    feed(std::env::var("CHROME").unwrap_or_default().as_bytes());
    feed(combo.as_bytes());
    Ok(format!("{hash:016x}\n"))
}

/// `cargo xtask shot [--theme a,b] [--mode light,dark] [--size WxH]`
///
/// Renders the gallery headless and saves `target/shots/gallery-<theme>-<mode>.png`
/// for each theme and mode (every one by default): a way to look at the
/// components without a display.
fn shot(args: &[String]) -> Result<()> {
    let root = repo_root();
    let themes: Vec<String> = match flag(args, "--theme") {
        Some(list) => list.split(',').map(str::to_owned).collect(),
        None => theme_names(&root)?,
    };
    let modes: Vec<&str> = match flag(args, "--mode") {
        Some(list) => list.split(',').collect(),
        None => vec!["light", "dark"],
    };
    let combos: Vec<String> = themes
        .iter()
        .flat_map(|t| modes.iter().map(move |m| format!("{t}:{m}")))
        .collect();
    run(Command::new(env!("CARGO"))
        .args([
            "build",
            "--quiet",
            "--package",
            "astryx-parity",
            "--bin",
            "gallery-shot",
        ])
        .current_dir(&root))?;
    let binary = parity_binary(&root)
        .with_file_name(format!("gallery-shot{}", std::env::consts::EXE_SUFFIX));
    let mut command = Command::new(binary);
    command
        .arg(root.join("target/shots"))
        .arg(combos.join(","))
        .current_dir(&root);
    if let Some(size) = flag(args, "--size") {
        command.args(["--size", size]);
    }
    run(&mut command)
}
/// Every exported theme, read from the token data so that xtask builds even
/// when the generated Rust is stale.
fn theme_names(root: &Path) -> Result<Vec<String>> {
    let path = root.join("crates/astryx-tokens/data/tokens.json");
    let json: Value = serde_json::from_str(
        &std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    json["themes"]
        .as_array()
        .ok_or("tokens.json has no themes")?
        .iter()
        .map(|t| {
            t["name"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "a theme has no name".to_string())
        })
        .collect()
}

/// Flags that take a value.
const VALUE_FLAGS: &[&str] = &["--theme", "--mode", "--case", "--size"];

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    let at = args.iter().position(|a| a == name)?;
    args.get(at + 1).map(String::as_str)
}

/// The first argument that is neither a flag nor a flag's value.
fn positional(args: &[String]) -> Option<&str> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if VALUE_FLAGS.contains(&arg.as_str()) {
            iter.next();
        } else if !arg.starts_with("--") {
            return Some(arg);
        }
    }
    None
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
    out.push_str(
        "    /// The theme's component restyling, in cascade order; see [`Tokens::component`].\n    pub components: &'static [ComponentRule],\n",
    );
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

fn component_rules(rules: &Value) -> Result<String> {
    let mut out = String::from("&[");
    for rule in rules.as_array().ok_or("component rules are not a list")? {
        let when = rule["when"]
            .as_array()
            .ok_or("rule conditions are not a list")?
            .iter()
            .map(|c| {
                format!(
                    "({:?}, {:?})",
                    c[0].as_str().unwrap_or_default(),
                    c[1].as_str().unwrap_or_default()
                )
            })
            .collect::<Vec<_>>();
        let state = rule["state"]
            .as_str()
            .map_or_else(|| "None".to_string(), |s| format!("Some({s:?})"));
        let mut declarations = Vec::new();
        for d in rule["declarations"]
            .as_array()
            .ok_or("declarations are not a list")?
        {
            let v = &d["value"];
            let value = match d["kind"].as_str().unwrap_or_default() {
                "color" => format!("StyleValue::Color({})", color(v)?),
                "currentColor" => format!("StyleValue::CurrentColor({})", float(v)?),
                "length" => format!("StyleValue::Length({})", float(v)?),
                "number" => format!("StyleValue::Number({})", float(v)?),
                "lengths" => format!(
                    "StyleValue::Lengths(&[{}])",
                    v.as_array()
                        .ok_or("lengths are not a list")?
                        .iter()
                        .map(float)
                        .collect::<Result<Vec<_>>>()?
                        .join(", ")
                ),
                "keyword" => format!("StyleValue::Keyword({:?})", v.as_str().unwrap_or_default()),
                "families" => format!("StyleValue::Families({})", value("families", v)?),
                other => return Err(format!("unknown component value kind {other}")),
            };
            declarations.push(format!(
                "Declaration {{ property: {:?}, value: {value} }}",
                d["property"].as_str().unwrap_or_default()
            ));
        }
        write!(
            out,
            "ComponentRule {{ component: {:?}, when: &[{}], state: {state}, declarations: &[{}] }},",
            rule["component"].as_str().unwrap_or_default(),
            when.join(", "),
            declarations.join(", ")
        )
        .unwrap();
    }
    out.push(']');
    Ok(out)
}

fn render_value(
    node: &Node,
    path: &mut Vec<String>,
    mode: &serde_json::Map<String, Value>,
    components: Option<&Value>,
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
    if let Some(rules) = components {
        writeln!(out, "components: {},", component_rules(rules)?).unwrap();
    }
    for (name, child) in &node.children {
        write!(out, "{name}: ").unwrap();
        if let Some(leaf) = &child.leaf {
            let entry = &mode[&leaf.token];
            writeln!(out, "{},", value(&leaf.kind, &entry["value"])?).unwrap();
        } else {
            path.push(name.clone());
            render_value(child, path, mode, None, out)?;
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

/// `Tokens::color_mut`: color tokens by CSS name, so a component can apply
/// the token overrides a theme scopes to it (Astryx sets `--color-*` custom
/// properties on the component's element).
fn render_color_lookup(reference: &serde_json::Map<String, Value>, out: &mut String) -> Result<()> {
    out.push_str(
        "impl Tokens {\n\
         \x20   /// The color token with the CSS name `name`, such as `\"--color-text-primary\"`.\n\
         \x20   #[must_use]\n\
         \x20   pub fn color_mut(&mut self, name: &str) -> Option<&mut Color> {\n\
         \x20       Some(match name {\n",
    );
    for (token, entry) in reference {
        if entry["kind"].as_str() == Some("color") {
            writeln!(
                out,
                "{token:?} => &mut self.{},",
                rust_path(token)?.join(".")
            )
            .unwrap();
        }
    }
    out.push_str("_ => return None,\n})\n}\n}\n\n");
    Ok(())
}
/// A theme's status icons as a Rust `Icons` value.
fn render_icons(name: &str, icons: &Value) -> Result<String> {
    let mut out = String::from("Icons { ");
    for which in ["success", "error", "warning"] {
        let icon = &icons[which];
        let missing = || format!("{name} has no {which} icon");
        let paint = &icon["paint"];
        let paint = match paint["kind"].as_str() {
            Some("fill") => format!(
                "IconPaint::Fill {{ even_odd: {} }}",
                paint["evenOdd"].as_bool().ok_or_else(missing)?
            ),
            Some("stroke") => {
                let cap = match paint["cap"].as_str() {
                    Some("butt") => "Butt",
                    Some("round") => "Round",
                    Some("square") => "Square",
                    other => return Err(format!("{name} {which} icon: stroke cap {other:?}")),
                };
                let join = match paint["join"].as_str() {
                    Some("miter") => "Miter",
                    Some("round") => "Round",
                    Some("bevel") => "Bevel",
                    other => return Err(format!("{name} {which} icon: stroke join {other:?}")),
                };
                format!(
                    "IconPaint::Stroke {{ width: {}, cap: StrokeCap::{cap}, join: StrokeJoin::{join} }}",
                    float(&paint["width"])?
                )
            }
            other => return Err(format!("{name} {which} icon: paint {other:?}")),
        };
        let paths = icon["paths"]
            .as_array()
            .ok_or_else(missing)?
            .iter()
            .map(|p| p.as_str().map(|p| format!("{p:?}")).ok_or_else(missing))
            .collect::<Result<Vec<_>>>()?;
        write!(
            out,
            "{which}: Icon {{ view_box: {}, paint: {paint}, paths: &[{}] }}, ",
            float(&icon["viewBox"])?,
            paths.join(", ")
        )
        .unwrap();
    }
    out.push('}');
    Ok(out)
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
         use crate::{{Color, ComponentRule, CubicBezier, Declaration, Icon, IconPaint, Icons, ShadowLayer, StrokeCap, StrokeJoin, StyleValue, Theme, TypeStyle}};\n\n",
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
    render_color_lookup(reference, &mut out)?;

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
            "pub static {ident}: Theme = Theme {{ name: {name:?}, package: {package:?}, version: {version:?}, icons: {},",
            render_icons(name, &theme["icons"])?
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
            let rules = &theme["components"][mode];
            if !rules.is_array() {
                return Err(format!("{name} has no {mode} component rules"));
            }
            render_value(&root, &mut Vec::new(), tokens, Some(rules), &mut out)?;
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
