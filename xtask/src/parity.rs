//! `cargo xtask parity`: Astryx web against gpui-astryx, per component.

use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, PoisonError},
};

use lexopt::{Arg, Parser, ValueExt as _};

use crate::util::{self, Combos, Result, install_node_tools, list, repo_root};

/// `parity <Component|all> [--theme a,b] [--mode light,dark] [--case a,b] [--fresh]`
pub(crate) struct Args {
    component: String,
    combos: Combos,
    cases: Option<String>,
    fresh: bool,
}

impl Args {
    pub(crate) fn parse(parser: &mut Parser) -> Result<Self> {
        let mut component = None;
        let mut combos = Combos::default();
        let mut cases = None;
        let mut fresh = false;
        while let Some(arg) = parser.next()? {
            match arg {
                Arg::Long("theme") => combos.themes = Some(list(parser)?),
                Arg::Long("mode") => combos.modes = Some(list(parser)?),
                Arg::Long("case") => cases = Some(parser.value()?.string()?),
                Arg::Long("fresh") => fresh = true,
                Arg::Value(value) if component.is_none() => component = Some(value.string()?),
                _ => return Err(arg.unexpected().into()),
            }
        }
        Ok(Self {
            component: component.ok_or("which component? `cargo xtask parity <Component|all>`")?,
            combos,
            cases,
            fresh,
        })
    }
}

/// `cargo xtask parity <Component|all> [--theme a,b] [--mode light,dark]
/// [--case a,b] [--fresh]`
///
/// Captures `parity/cases/<component>.json` with Astryx web in headless
/// Chrome, renders the same cases with gpui-astryx headless, and compares.
/// Exits non-zero unless every case matches. A web capture is reused while
/// nothing it depends on changed (see `web_key`); `--fresh` recaptures.
/// `--case` renders and compares only the named cases.
pub(crate) fn run(args: &Args) -> Result<()> {
    let root = repo_root();
    let component = args.component.as_str();
    let combos = args.combos.resolve(&root)?;
    let cases = root.join(format!("parity/cases/{}.json", component.to_lowercase()));
    if component != "all" && !cases.exists() {
        return Err(format!("no cases at {}", cases.display()).into());
    }
    // One build up front: the runs below call the binary directly, so that
    // components can run side by side without contending for Cargo's lock.
    util::run(
        Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--package", "astryx-parity"])
            .current_dir(&root),
    )?;
    install_node_tools(&root)?;
    let browsers = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4));
    if component != "all" {
        snapshot(&root, &component.to_lowercase())?;
        return parity_one(&root, component, args, &combos, browsers, &mut |line| {
            println!("{line}");
        });
    }
    let dir = root.join("parity/cases");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            (path.extension()? == "json").then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .collect();
    names.sort();
    for name in &names {
        snapshot(&root, name)?;
    }
    // Each component is one Chrome and one GPUI process at a time; a few
    // side by side keep every core busy without starving any of them.
    let workers = std::thread::available_parallelism()
        .map_or(2, |n| (n.get() / 3).clamp(1, 4))
        .min(names.len());
    let browsers = (browsers / workers).max(1);
    let queue = Mutex::new(names.iter());
    let failed = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let Some(name) = queue.lock().unwrap_or_else(PoisonError::into_inner).next()
                    else {
                        break;
                    };
                    let mut log = Vec::new();
                    let result = parity_one(&root, name, args, &combos, browsers, &mut |line| {
                        log.push(line);
                    });
                    // A component's output stays together.
                    let mut out = std::io::stdout().lock();
                    for line in &log {
                        let _ = writeln!(out, "{line}");
                    }
                    if let Err(e) = result {
                        let _ = writeln!(out, "error: {e}");
                        failed
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(name.clone());
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap_or_else(PoisonError::into_inner);
    failed.sort();
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("no parity for {}", failed.join(", ")).into())
    }
}

fn parity_one(
    root: &Path,
    component: &str,
    args: &Args,
    combos: &[String],
    jobs: usize,
    log: &mut dyn FnMut(String),
) -> Result<()> {
    let name = component.to_lowercase();
    let out = root.join("target/parity").join(&name);
    let cases = out.join("cases.json");

    let combo_dir = |combo: &str| out.join(combo.replace(':', "-"));
    let mut stale = Vec::new();
    let mut keys = Vec::new();
    for combo in combos {
        let key = web_key(root, &cases, combo)?;
        let dir = combo_dir(combo);
        let cached = fs::read_to_string(dir.join("web.key")).is_ok_and(|k| k == key)
            && dir.join("web.json").exists();
        if args.fresh || !cached {
            if dir.exists() {
                fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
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
            return Err(format!("the web capture failed with {}", output.status).into());
        }
        for (dir, key) in keys {
            fs::write(dir.join("web.key"), key).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }

    let mut gpui = Command::new(parity_binary(root));
    gpui.arg(&cases)
        .arg(&out)
        .arg(combos.join(","))
        .current_dir(root);
    if let Some(list) = &args.cases {
        gpui.args(["--case", list]);
    }
    let output = gpui
        .output()
        .map_err(|e| format!("could not run astryx-parity: {e}"))?;
    log_output(&output, log);
    match output.status.code() {
        Some(0) => Ok(()),
        Some(1) => Err(format!("{component} does not match Astryx yet").into()),
        _ => Err(format!("astryx-parity failed with {}", output.status).into()),
    }
}

/// Copies `parity/cases/<name>.json` to `target/parity/<name>/cases.json`,
/// which both sides read: a case file edited during a run does not reach
/// one side and not the other, or a parity binary built before the edit.
fn snapshot(root: &Path, name: &str) -> Result<()> {
    let from = root.join("parity/cases").join(format!("{name}.json"));
    let out = root.join("target/parity").join(name);
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    fs::copy(&from, out.join("cases.json")).map_err(|e| format!("{}: {e}", from.display()))?;
    Ok(())
}

fn log_output(output: &std::process::Output, log: &mut dyn FnMut(String)) {
    for stream in [&output.stdout, &output.stderr] {
        for line in String::from_utf8_lossy(stream).lines() {
            log(line.to_owned());
        }
    }
}

pub(crate) fn parity_binary(root: &Path) -> PathBuf {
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
        feed(&fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
    }
    feed(std::env::var("CHROME").unwrap_or_default().as_bytes());
    feed(combo.as_bytes());
    Ok(format!("{hash:016x}\n"))
}
