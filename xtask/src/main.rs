//! `cargo verify` — the single completion gate for humans and AI agents.
//!
//! Runs formatting, lints, tests, TypeScript checks, spec traceability and
//! anti-cheating checks. An agent is not done until this exits 0.

mod evals;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    match cmd.as_str() {
        "verify" => verify(),
        "oracle" => oracle(),
        "review" => review(&std::env::args().skip(2).collect::<Vec<_>>()),
        "evals" => evals::run(&std::env::args().skip(2).collect::<Vec<_>>(), &root()),
        _ => {
            eprintln!("usage: cargo xtask verify   (alias: cargo verify)");
            ExitCode::from(2)
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives one level below the workspace root")
        .to_path_buf()
}

fn verify() -> ExitCode {
    let root = root();
    let mut failures: Vec<String> = Vec::new();

    let steps: &[(&str, &str, &[&str])] = &[
        ("cargo fmt", "cargo", &["fmt", "--all", "--check"]),
        (
            "cargo clippy",
            "cargo",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        ),
        ("cargo test", "cargo", &["test", "--workspace", "--quiet"]),
    ];
    for (name, prog, args) in steps {
        run_step(&root, name, prog, args, &mut failures);
    }

    if root.join("packages/ui/node_modules").exists() {
        let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
        run_step(
            &root,
            "ts typecheck",
            npm,
            &["--prefix", "packages/ui", "run", "--silent", "typecheck"],
            &mut failures,
        );
        run_step(
            &root,
            "ts test",
            npm,
            &["--prefix", "packages/ui", "run", "--silent", "test"],
            &mut failures,
        );
    } else {
        failures.push(
            "packages/ui/node_modules missing: run `npm --prefix packages/ui install`".into(),
        );
    }

    failures.extend(check_traceability(&root));
    failures.extend(check_no_disabled_tests(&root));

    if failures.is_empty() {
        println!("verify: OK");
        ExitCode::SUCCESS
    } else {
        eprintln!("\nverify: FAILED");
        for f in &failures {
            eprintln!("  - {f}");
        }
        ExitCode::from(1)
    }
}

fn run_step(root: &Path, name: &str, prog: &str, args: &[&str], failures: &mut Vec<String>) {
    println!("==> {name}");
    match Command::new(prog).args(args).current_dir(root).status() {
        Ok(s) if s.success() => {}
        Ok(s) => failures.push(format!("{name} failed ({s})")),
        Err(e) => failures.push(format!("{name} could not run: {e}")),
    }
}

/// Source files (Rust and TS) excluding build output and this checker itself.
fn source_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for dir in ["crates", "packages"] {
        walk(&root.join(dir), &mut out);
    }
    out.sort();
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if name != "node_modules" && name != "target" {
                walk(&p, out);
            }
        } else if matches!(p.extension().and_then(|x| x.to_str()), Some("rs" | "ts")) {
            out.push(p);
        }
    }
}

/// Collect `SUI-SPEC-...` ids appearing in text.
fn spec_ids_in(text: &str) -> Vec<String> {
    const PREFIX: &str = "SUI-SPEC-";
    let mut ids = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find(PREFIX) {
        let tail = &rest[pos..];
        let end = tail
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'))
            .unwrap_or(tail.len());
        ids.push(tail[..end].trim_end_matches('-').to_string());
        rest = &tail[end..];
    }
    ids
}

/// Every declared spec id needs a test reference; every id used in code must be declared.
fn check_traceability(root: &Path) -> Vec<String> {
    let mut failures = Vec::new();
    let mut declared = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join("docs/spec")) {
        for e in entries.flatten() {
            let text = fs::read_to_string(e.path()).unwrap_or_default();
            for line in text.lines() {
                if let Some(id) = line.trim().strip_prefix("- id: ") {
                    declared.push(id.trim().to_string());
                }
            }
        }
    }
    let mut referenced = Vec::new();
    for f in source_files(root) {
        if f.ends_with("xtask/src/main.rs") {
            continue;
        }
        let text = fs::read_to_string(&f).unwrap_or_default();
        referenced.extend(spec_ids_in(&text));
    }
    for id in &declared {
        if !referenced.contains(id) {
            failures.push(format!("spec {id} has no test/code reference"));
        }
    }
    for id in &referenced {
        if !declared.contains(id) {
            failures.push(format!("code references undeclared spec {id}"));
        }
    }
    failures.sort();
    failures.dedup();
    failures
}

/// Reject disabled tests; agents must not hide failures.
fn check_no_disabled_tests(root: &Path) -> Vec<String> {
    let banned = [
        "#[ignore",
        ".skip(",
        "xit(",
        "xtest(",
        "test.todo(",
        "it.skip",
        "test.skip",
    ];
    let mut failures = Vec::new();
    for f in source_files(root) {
        if f.ends_with("xtask/src/main.rs") {
            continue;
        }
        let text = fs::read_to_string(&f).unwrap_or_default();
        for pat in banned {
            if text.contains(pat) {
                failures.push(format!("{}: disabled test marker `{pat}`", f.display()));
            }
        }
    }
    failures
}

/// `cargo xtask oracle`: compare predicted layout with a real browser (SUI-SPEC-ORACLE).
/// Not part of `verify` because it needs a browser; run it locally and in a browser-equipped CI job.
fn oracle() -> ExitCode {
    let root = root();
    let mut failures = Vec::new();
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    if !root.join("tools/oracle/node_modules").exists() {
        run_step(
            &root,
            "oracle npm install",
            npm,
            &["--prefix", "tools/oracle", "install"],
            &mut failures,
        );
    }
    let out = Command::new("cargo")
        .args([
            "run",
            "--quiet",
            "-p",
            "safeui-cli",
            "--",
            "layout",
            "--rules",
            "examples/rules.yaml",
            "examples/dynamic-ok",
            "examples/dynamic-bad",
            "examples/dynamic-cjk",
            "examples/screens",
            "examples/apps3",
        ])
        .current_dir(&root)
        .output();
    let layout = match out {
        Ok(o) if o.status.success() => o.stdout,
        _ => {
            eprintln!("oracle: `safeui layout` failed");
            return ExitCode::from(1);
        }
    };
    let tmp = std::env::temp_dir().join("safeui-oracle-layout.json");
    if fs::write(&tmp, layout).is_err() {
        eprintln!("oracle: cannot write {}", tmp.display());
        return ExitCode::from(1);
    }
    let tmp = tmp.to_string_lossy().into_owned();
    run_step(
        &root,
        "browser oracle",
        "node",
        &[
            "--experimental-strip-types",
            "--no-warnings",
            "tools/oracle/run.mjs",
            &tmp,
        ],
        &mut failures,
    );
    run_step(
        &root,
        "compiled app in a browser",
        "node",
        &[
            "--experimental-strip-types",
            "--no-warnings",
            "tools/oracle/e2e.mjs",
        ],
        &mut failures,
    );
    run_step(
        &root,
        "demo server in a browser",
        "node",
        &[
            "--experimental-strip-types",
            "--no-warnings",
            "tools/oracle/demo-check.mjs",
        ],
        &mut failures,
    );
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        eprintln!("oracle failed: {failures:?}");
        ExitCode::from(1)
    }
}

/// Run `safeui <args>` and return stdout. Exit codes 0..=2 are normal results (pass/fail/review).
fn safeui_stdout(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut full = vec!["run", "--quiet", "-p", "safeui-cli", "--"];
    full.extend_from_slice(args);
    let out = Command::new("cargo")
        .args(&full)
        .current_dir(root)
        .output()
        .map_err(|e| e.to_string())?;
    match out.status.code() {
        Some(0..=2) => Ok(out.stdout),
        _ => Err(String::from_utf8_lossy(&out.stderr).into_owned()),
    }
}

/// `cargo xtask review <before-path> <after-path> --out <dir> [--rules <file>]` (SUI-SPEC-REVIEW).
fn review(args: &[String]) -> ExitCode {
    let root = root();
    let mut it = args.iter();
    let (mut paths, mut out_dir, mut rules) = (Vec::new(), None, "safeui.rules.yaml".to_string());
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out_dir = it.next().cloned(),
            "--rules" => rules = it.next().cloned().unwrap_or(rules),
            _ => paths.push(a.clone()),
        }
    }
    let (Some(out_dir), [before, after]) = (out_dir, paths.as_slice()) else {
        eprintln!(
            "usage: cargo xtask review <before-path> <after-path> --out <dir> [--rules <file>]"
        );
        return ExitCode::from(2);
    };
    let tmp = std::env::temp_dir().join("safeui-review");
    let _ = fs::create_dir_all(&tmp);
    let write = |name: &str, bytes: Vec<u8>| -> Result<String, String> {
        let p = tmp.join(name);
        fs::write(&p, bytes).map_err(|e| e.to_string())?;
        Ok(p.to_string_lossy().into_owned())
    };
    let result = (|| -> Result<(), String> {
        let b = write(
            "before.json",
            safeui_stdout(&root, &["layout", "--rules", &rules, before])?,
        )?;
        let a = write(
            "after.json",
            safeui_stdout(&root, &["layout", "--rules", &rules, after])?,
        )?;
        let d = write(
            "diff.json",
            safeui_stdout(&root, &["diff", &b, &a, "--all"])?,
        )?;
        let c = write(
            "check.json",
            safeui_stdout(
                &root,
                &["check", "--rules", &rules, "--format", "json", after],
            )?,
        )?;
        let status = Command::new("node")
            .args([
                "--experimental-strip-types",
                "--no-warnings",
                "tools/oracle/review.mjs",
                &b,
                &a,
                &d,
                &c,
                &out_dir,
            ])
            .current_dir(&root)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("review.mjs failed ({status})"))
        }
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("review failed: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::spec_ids_in;

    #[test]
    fn extracts_spec_ids() {
        let ids = spec_ids_in("// SUI-SPEC-A-B and SUI-SPEC-C1.");
        assert_eq!(ids, vec!["SUI-SPEC-A-B", "SUI-SPEC-C1"]);
    }
}
