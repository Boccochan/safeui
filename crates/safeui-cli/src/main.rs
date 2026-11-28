//! `safeui check --rules <file> [--format human|json] <paths...>` (SUI-SPEC-CLI-CHECK).

use safeui_check::check_source;
use safeui_diag::{exit_code, sort_diagnostics, to_json, Diagnostic, Severity};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(std::env::args().collect::<Vec<_>>().split_off(1)) {
        Ok(code) => ExitCode::from(code),
        Err(msg) => {
            eprintln!("safeui: {msg}");
            ExitCode::from(64)
        }
    }
}

struct Options {
    rules: PathBuf,
    json: bool,
    paths: Vec<PathBuf>,
}

fn parse_args(args: Vec<String>) -> Result<Options, String> {
    let mut it = args.into_iter();
    if it.next().as_deref() != Some("check") {
        return Err("usage: safeui check --rules <file> [--format human|json] <paths...>".into());
    }
    let (mut rules, mut json, mut paths) = (None, false, Vec::new());
    while let Some(a) = it.next() {
        match a.as_str() {
            "--rules" => rules = Some(PathBuf::from(it.next().ok_or("--rules needs a value")?)),
            "--format" => match it.next().as_deref() {
                Some("json") => json = true,
                Some("human") => json = false,
                _ => return Err("--format must be `human` or `json`".into()),
            },
            _ => paths.push(PathBuf::from(a)),
        }
    }
    Ok(Options {
        rules: rules.ok_or("--rules <file> is required")?,
        json,
        paths,
    })
}

fn run(args: Vec<String>) -> Result<u8, String> {
    let opts = parse_args(args)?;
    let yaml = std::fs::read_to_string(&opts.rules)
        .map_err(|e| format!("cannot read {}: {e}", opts.rules.display()))?;
    let rules = safeui_rules::parse(&yaml).map_err(|e| e.to_string())?;

    let mut files = Vec::new();
    for p in &opts.paths {
        collect(p, &mut files);
    }
    files.sort();
    files.dedup();

    let mut diags = Vec::new();
    for f in &files {
        let source =
            std::fs::read_to_string(f).map_err(|e| format!("cannot read {}: {e}", f.display()))?;
        // Forward slashes keep output identical across platforms.
        let name = f.to_string_lossy().replace('\\', "/");
        diags.extend(check_source(&name, &source, &rules));
    }
    sort_diagnostics(&mut diags);

    if opts.json {
        println!("{}", to_json(&diags));
    } else {
        print_human(&diags, files.len());
    }
    Ok(exit_code(&diags) as u8)
}

fn collect(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        let mut children: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        children.sort();
        for c in children {
            let skip = c
                .file_name()
                .is_some_and(|n| n == "node_modules" || n == "target");
            if !skip {
                collect(&c, out);
            }
        }
    } else if matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("ts" | "tsx")
    ) {
        out.push(path.to_path_buf());
    }
}

fn print_human(diags: &[Diagnostic], files: usize) {
    for d in diags {
        let sev = match d.severity {
            Severity::Error => "error",
            Severity::NeedsReview => "needs_review",
            Severity::Warning => "warning",
        };
        println!("{sev}[{}]: {}", d.code, d.message);
        println!(
            "  --> {}:{}:{}",
            d.location.file, d.location.line, d.location.column
        );
        if let Some(e) = &d.expected {
            println!("  expected: {e}");
        }
        if let Some(f) = &d.found {
            println!("  found: {f}");
        }
        if let Some(h) = &d.help {
            println!("  help: {h}");
        }
        if !d.repro_path.is_empty() {
            println!("  repro: {}", d.repro_path.join(" -> "));
        }
        println!();
    }
    println!("checked {files} file(s), {} diagnostic(s)", diags.len());
}
