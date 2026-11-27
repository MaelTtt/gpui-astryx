//! The check that every theme rule the token exporter exports is read: a
//! rule no component asks for restyles nothing, and parity cannot catch
//! that when the web side paints the rule nowhere visible either.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

use gpui_astryx::{
    AnyElement, AstryxStyled as _, Context, IntoElement, ParentElement as _, Render,
    TestAppContext, Theme, Window, div,
    tokens::{Mode, audit, themes},
};

use crate::{cases, format::CaseFile};

/// Exported rules for ported components that no component reads, and why
/// that is right: (theme target, property, reason).
const IGNORED: &[(&str, &str, &str)] = &[
    (
        "field",
        "border-radius",
        "Astryx's Field root is a layout wrapper with no fill, border or clip, so its radius paints nothing",
    ),
    (
        "progress-bar-mark",
        "background-color",
        "ProgressBar's marks are not ported yet (README, Known gaps)",
    ),
    (
        "text-input",
        "padding-block",
        "a one-line field's height is fixed by its size and its line is centered (Astryx Field/inputStyles.stylex.ts), so block padding moves nothing",
    ),
];

/// Astryx components a ported component renders inside, whose theme
/// targets count as ported: TextInput and TextArea sit in a Field.
const COMPOSED: &[&str] = &["Field", "FieldStatus"];

/// Every parity case, side by side.
struct Page {
    cases: Vec<(String, crate::format::Case)>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .astryx_page(cx)
            .children(
                self.cases
                    .iter()
                    .enumerate()
                    .map(|(i, (component, case))| -> AnyElement {
                        cases::build(component, case, format!("case-{i}").into())
                            .unwrap_or_else(|e| panic!("{component} {}: {e}", case.name))
                    }),
            )
    }
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The theme targets of the ported components (those with parity cases,
/// plus `COMPOSED`), from `parity/contracts.json`.
fn ported_targets(cases: &[(String, crate::format::Case)]) -> BTreeSet<String> {
    let contracts: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo().join("parity/contracts.json")).expect("parity/contracts.json"),
    )
    .expect("json");
    let ported: BTreeSet<&str> = cases
        .iter()
        .map(|(component, _)| component.as_str())
        .chain(COMPOSED.iter().copied())
        .collect();
    ported
        .iter()
        .flat_map(|component| {
            contracts["components"][component]["themeTargets"]
                .as_array()
                .unwrap_or_else(|| {
                    panic!("parity/contracts.json: no theme targets for {component}")
                })
                .iter()
                .map(|target| target["name"].as_str().expect("target name").to_owned())
        })
        .collect()
}

fn all_cases() -> Vec<(String, crate::format::Case)> {
    let mut paths: Vec<PathBuf> = fs::read_dir(repo().join("parity/cases"))
        .expect("parity/cases")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
        .iter()
        .flat_map(|path| {
            let file: CaseFile =
                serde_json::from_str(&fs::read_to_string(path).expect("case file")).expect("json");
            let component = file.component;
            file.cases
                .into_iter()
                .map(move |case| (component.clone(), case))
        })
        .collect()
}

#[gpui::test]
fn every_theme_rule_is_read(cx: &mut TestAppContext) {
    cx.update(gpui_astryx::init);
    let cases = all_cases();
    let targets = ported_targets(&cases);
    let (_, cx) = cx.add_window_view(|_, _| Page { cases });
    // Reads from setting up the window are not part of the audit.
    let _ = audit::take();
    for theme in themes::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            cx.update(|window, cx| {
                Theme::set_theme(theme, cx);
                Theme::set_mode(mode, cx);
                window.refresh();
                window.draw(cx).clear(cx);
            });
        }
    }
    let reads = audit::take();
    let read = |component: &str, property: &str| {
        let property = if property.starts_with("--") {
            audit::SCOPED_TOKENS
        } else {
            property
        };
        reads.contains(&(component.into(), property.into()))
    };

    // Unread rule properties, with the themes that set them.
    let mut unread = BTreeMap::<(&str, &str), Vec<&str>>::new();
    for theme in themes::ALL {
        for mode in [Mode::Light, Mode::Dark] {
            for rule in theme.tokens(mode).components {
                if !targets.contains(rule.component) {
                    continue;
                }
                for declaration in rule.declarations {
                    if !read(rule.component, declaration.property) {
                        let themes = unread
                            .entry((rule.component, declaration.property))
                            .or_default();
                        if !themes.contains(&theme.name) {
                            themes.push(theme.name);
                        }
                    }
                }
            }
        }
    }
    let ignored = |key: &(&str, &str)| IGNORED.iter().any(|(c, p, _)| (*c, *p) == *key);
    let missed: Vec<String> = unread
        .iter()
        .filter(|(key, _)| !ignored(key))
        .map(|((component, property), themes)| {
            format!("{component} {property} (set by {})", themes.join(", "))
        })
        .collect();
    assert!(
        missed.is_empty(),
        "theme rules for ported components that nothing reads; read them, or list them in IGNORED with the reason:\n  {}",
        missed.join("\n  ")
    );
    let stale: Vec<_> = IGNORED
        .iter()
        .filter(|(c, p, _)| !unread.contains_key(&(*c, *p)))
        .collect();
    assert!(
        stale.is_empty(),
        "IGNORED lists rules that are read or no longer exported: {stale:?}"
    );

    // Per ported theme target, what is read and what is deliberately not,
    // for `cargo xtask astryx`.
    let mut report = serde_json::Map::new();
    for target in &targets {
        let read: Vec<&str> = reads
            .iter()
            .filter(|(component, _)| component == target)
            .map(|(_, property)| property.as_str())
            .collect();
        let unread: serde_json::Map<String, serde_json::Value> = IGNORED
            .iter()
            .filter(|(component, _, _)| component == target)
            .map(|(_, property, reason)| ((*property).to_owned(), (*reason).into()))
            .collect();
        let mut entry = serde_json::Map::new();
        entry.insert("reads".into(), read.into());
        if !unread.is_empty() {
            entry.insert("unread".into(), unread.into());
        }
        report.insert(target.clone(), entry.into());
    }
    let json = serde_json::to_string_pretty(&serde_json::json!({
        "about": "For each ported Astryx theme target: the theme rule properties gpui-astryx reads (`--*` is every scoped token), and exported ones it deliberately leaves unread. Written by the every_theme_rule_is_read test in crates/parity.",
        "targets": report,
    }))
    .expect("json")
        + "\n";
    let path = repo().join("parity/theme-reads.json");
    // A Windows checkout may turn the file's line endings into CRLF.
    let current = fs::read_to_string(&path).map(|s| s.replace("\r\n", "\n"));
    if current.ok().as_deref() != Some(&json) {
        if std::env::var_os("UPDATE_THEME_READS").is_some() {
            fs::write(&path, json).expect("write parity/theme-reads.json");
        } else {
            panic!(
                "parity/theme-reads.json is out of date; run `UPDATE_THEME_READS=1 cargo test -p astryx-parity every_theme_rule_is_read`"
            );
        }
    }
}
