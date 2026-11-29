//! SafeUI CLI. Subcommands: check, explain, rules, components, mcp.
//! Specs: SUI-SPEC-CLI-CHECK, SUI-SPEC-CLI-EXPLAIN, SUI-SPEC-CLI-RULES, SUI-SPEC-MCP.

mod components;
mod contract;
mod diff;
mod ledger;
mod mcp;

use rayon::prelude::*;
use safeui_check::{check_source, explain::explain};
use safeui_diag::{exit_code, sort_diagnostics, to_json, to_sarif, Diagnostic, Severity};
use safeui_rules::Rules;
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
    rules: Option<PathBuf>,
    json: bool,
    sarif: bool,
    ledger: Option<PathBuf>,
    paths: Vec<String>,
}

fn parse_flags(args: Vec<String>) -> Result<Options, String> {
    let mut it = args.into_iter();
    let (mut rules, mut json, mut sarif, mut paths) = (None, false, false, Vec::new());
    let mut ledger = None;
    while let Some(a) = it.next() {
        match a.as_str() {
            "--rules" => rules = Some(PathBuf::from(it.next().ok_or("--rules needs a value")?)),
            "--ledger" => ledger = Some(PathBuf::from(it.next().ok_or("--ledger needs a value")?)),
            "--format" => match it.next().as_deref() {
                Some("json") => json = true,
                Some("sarif") => sarif = true,
                Some("human") => json = false,
                _ => return Err("--format must be `human`, `json` or `sarif`".into()),
            },
            _ => paths.push(a),
        }
    }
    Ok(Options {
        rules,
        json,
        sarif,
        ledger,
        paths,
    })
}

pub fn load_rules(path: &Path) -> Result<Rules, String> {
    let yaml = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    safeui_rules::parse(&yaml).map_err(|e| e.to_string())
}

fn run(args: Vec<String>) -> Result<u8, String> {
    let usage = "usage: safeui <check|explain|rules|components|trust|ledger-template|msw|contract-test|mcp> ...";
    let (cmd, rest) = args.split_first().ok_or(usage)?;
    let opts = parse_flags(rest.to_vec())?;
    let rules_path = || opts.rules.clone().ok_or("--rules <file> is required");
    match cmd.as_str() {
        "check" => {
            let rules = load_rules(&rules_path()?)?;
            let (mut diags, files) = check_paths(&rules, &opts.paths)?;
            if let Some(l) = &opts.ledger {
                let text = std::fs::read_to_string(l)
                    .map_err(|e| format!("cannot read {}: {e}", l.display()))?;
                let led = ledger::parse(&text)?;
                ledger::apply(&mut diags, &led, &read_texts(&opts.paths)?);
                sort_diagnostics(&mut diags);
            }
            if opts.sarif {
                println!("{}", to_sarif(&diags));
            } else if opts.json {
                println!("{}", to_json(&diags));
            } else {
                print_human(&diags, files);
            }
            log_eval_run(&diags);
            Ok(exit_code(&diags) as u8)
        }
        "explain" => {
            let code = opts.paths.first().ok_or("usage: safeui explain <CODE>")?;
            let e = explain(code).ok_or_else(|| format!("unknown diagnostic code {code}"))?;
            println!(
                "{}: {}\n\n{}\n\nbad:  {}\ngood: {}",
                e.code, e.title, e.why, e.bad, e.good
            );
            Ok(0)
        }
        "rules-check" => {
            let rules = load_rules(&rules_path()?)?;
            let problems = safeui_rules::lint(&rules);
            println!("{}", serde_json::json!({ "problems": problems }));
            Ok(u8::from(!problems.is_empty()))
        }
        "rules" => {
            println!("{}", rules_json(&load_rules(&rules_path()?)?));
            Ok(0)
        }
        "components" => {
            println!("{}", components::SPEC);
            Ok(0)
        }
        "layout" => {
            let rules = load_rules(&rules_path()?)?;
            println!("{}", layout_json(&rules, &opts.paths)?);
            Ok(0)
        }
        "diff" => {
            let all = opts.paths.iter().any(|p| p == "--all");
            let files: Vec<_> = opts.paths.iter().filter(|p| *p != "--all").collect();
            let [a, b] = files.as_slice() else {
                return Err("usage: safeui diff <before.json> <after.json> [--all]".into());
            };
            let read = |p: &&String| -> Result<serde_json::Value, String> {
                let t = std::fs::read_to_string(p).map_err(|e| format!("cannot read {p}: {e}"))?;
                serde_json::from_str(&t).map_err(|e| format!("{p} is not valid JSON: {e}"))
            };
            let changes = diff::diff(&read(a)?, &read(b)?, all)?;
            println!("{}", serde_json::json!({ "changes": changes }));
            Ok(u8::from(!changes.is_empty()))
        }
        "ledger-template" => {
            let rules = load_rules(&rules_path()?)?;
            let (diags, _) = check_paths(&rules, &opts.paths)?;
            println!("{}", ledger::template(&diags, &read_texts(&opts.paths)?));
            Ok(0)
        }
        "contract-test" => {
            let (rec, paths): (Vec<&String>, Vec<&String>) = (
                opts.paths.iter().filter(|p| p.ends_with(".json")).collect(),
                opts.paths
                    .iter()
                    .filter(|p| !p.ends_with(".json"))
                    .collect(),
            );
            let [rec] = rec.as_slice() else {
                return Err("usage: safeui contract-test <recording.json> <paths>".into());
            };
            let text =
                std::fs::read_to_string(rec).map_err(|e| format!("cannot read {rec}: {e}"))?;
            let recorded: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| format!("{rec} is not valid JSON: {e}"))?;
            let mut files = Vec::new();
            for p in &paths {
                collect(Path::new(p), &mut files);
            }
            files.sort();
            let mut machines = Vec::new();
            for f in &files {
                let source = std::fs::read_to_string(f)
                    .map_err(|e| format!("cannot read {}: {e}", f.display()))?;
                machines.extend(
                    safeui_check::staged_machines(&f.to_string_lossy().replace('\\', "/"), &source)
                        .unwrap_or_default(),
                );
            }
            let findings = contract::check(&machines, &recorded)?;
            println!("{}", serde_json::json!({ "findings": findings }));
            Ok(u8::from(!findings.is_empty()))
        }
        "msw" => {
            let mut files = Vec::new();
            for p in &opts.paths {
                collect(Path::new(p), &mut files);
            }
            files.sort();
            files.dedup();
            for f in &files {
                let source = std::fs::read_to_string(f)
                    .map_err(|e| format!("cannot read {}: {e}", f.display()))?;
                println!(
                    "{}",
                    safeui_check::msw_module(&f.to_string_lossy().replace('\\', "/"), &source)
                );
            }
            Ok(0)
        }
        "trust" => {
            println!("{}", trust_json(&opts.paths)?);
            Ok(0)
        }
        "hook" => hook(&opts),
        "mcp" => {
            let rules = load_rules(&rules_path()?)?;
            mcp::serve(&rules).map_err(|e| e.to_string())?;
            Ok(0)
        }
        _ => Err(usage.into()),
    }
}

/// PostToolUse hook entry point (SUI-SPEC-CLI-HOOK). Exit 2 feeds stderr back to the agent.
fn hook(opts: &Options) -> Result<u8, String> {
    let mut input = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut input).map_err(|e| e.to_string())?;
    let rules_path = opts
        .rules
        .clone()
        .unwrap_or_else(|| PathBuf::from("safeui.rules.yaml"));
    if !rules_path.exists() {
        return Ok(0);
    }
    Ok(hook_decision(&input, &load_rules(&rules_path)?))
}

fn hook_decision(input: &str, rules: &Rules) -> u8 {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(input) else {
        return 0;
    };
    let Some(file) = v["tool_input"]["file_path"].as_str() else {
        return 0;
    };
    if !(file.ends_with(".ts") || file.ends_with(".tsx")) {
        return 0;
    }
    let Ok((diags, files)) = check_paths(rules, &[file.to_string()]) else {
        return 0;
    };
    if exit_code(&diags) == 1 {
        let mut buf = Vec::new();
        render_human(&mut buf, &diags, files);
        eprint!("{}", String::from_utf8_lossy(&buf));
        2
    } else {
        0
    }
}

/// Predicted layout as JSON (SUI-SPEC-ORACLE): file -> machine -> state -> node rects.
/// `safeui trust <paths>`: the islands (trusted, unchecked components) of the app, as deterministic JSON.
/// Source text of every file under `paths`, by the name diagnostics use.
fn read_texts(paths: &[String]) -> Result<std::collections::BTreeMap<String, String>, String> {
    let mut files = Vec::new();
    for p in paths {
        collect(Path::new(p), &mut files);
    }
    let mut out = std::collections::BTreeMap::new();
    for f in files {
        let text =
            std::fs::read_to_string(&f).map_err(|e| format!("cannot read {}: {e}", f.display()))?;
        out.insert(f.to_string_lossy().replace('\\', "/"), text);
    }
    Ok(out)
}

fn trust_json(paths: &[String]) -> Result<String, String> {
    let mut files = Vec::new();
    for p in paths {
        collect(Path::new(p), &mut files);
    }
    files.sort();
    files.dedup();
    let mut islands = Vec::new();
    for f in &files {
        let source =
            std::fs::read_to_string(f).map_err(|e| format!("cannot read {}: {e}", f.display()))?;
        let name = f.to_string_lossy().replace('\\', "/");
        for i in safeui_check::trust_report(&name, &source) {
            islands.push(serde_json::json!({
                "file": name, "machine": i.machine, "state": i.state, "id": i.id,
                "component": i.component, "role": i.role, "events": i.events, "tested": i.tested
            }));
        }
    }
    let tested = islands.iter().filter(|i| !i["tested"].is_null()).count();
    Ok(serde_json::json!({
        "islands": islands,
        "summary": { "islands": islands.len(), "with_contract_test": tested, "without_contract_test": islands.len() - tested }
    })
    .to_string())
}

fn layout_json(rules: &Rules, paths: &[String]) -> Result<String, String> {
    let mut files = Vec::new();
    for p in paths {
        collect(Path::new(p), &mut files);
    }
    files.sort();
    files.dedup();
    let mut out = Vec::new();
    for f in &files {
        let source =
            std::fs::read_to_string(f).map_err(|e| format!("cannot read {}: {e}", f.display()))?;
        let name = f.to_string_lossy().replace('\\', "/");
        for sl in safeui_check::machine_layouts(&name, &source, rules) {
            let nodes: Vec<_> = sl
                .nodes
                .iter()
                .map(
                    |(id, r)| serde_json::json!({"id": id, "parent": sl.parents.get(id), "x": r.x, "y": r.y, "w": r.w, "h": r.h}),
                )
                .collect();
            out.push(serde_json::json!({
                "file": name, "machine": sl.machine, "state": sl.state, "nodes": nodes,
                "when": sl.when.iter().map(|(k, v)| (k.clone(), safeui_check::model::Atom::parse(k).label(*v))).collect::<std::collections::BTreeMap<_, _>>(),
                "context": sl.context
            }));
        }
    }
    Ok(serde_json::json!({
        "viewport": {"width": rules.viewport.width, "height": rules.viewport.height},
        "colors": rules.colors,
        "assets": rules.assets,
        "states": out
    })
    .to_string())
}

pub fn rules_json(r: &Rules) -> String {
    serde_json::json!({
        "version": r.version,
        "palette": r.palette,
        "space_steps": r.space_steps,
        "forbidden_apis": r.forbidden_apis,
        "forbidden_props": r.forbidden_props,
        "layers": r.layers,
        "colors": r.colors,
    })
    .to_string()
}

/// Check files/directories in sorted order; returns diagnostics and the file count.
pub fn check_paths(rules: &Rules, paths: &[String]) -> Result<(Vec<Diagnostic>, usize), String> {
    let mut files = Vec::new();
    for p in paths {
        collect(Path::new(p), &mut files);
    }
    files.sort();
    files.dedup();

    // Files are checked in parallel; the final sort makes output independent of scheduling.
    let per_file: Result<Vec<Vec<Diagnostic>>, String> = files
        .par_iter()
        .map(|f| {
            let source = std::fs::read_to_string(f)
                .map_err(|e| format!("cannot read {}: {e}", f.display()))?;
            // Forward slashes keep output identical across platforms.
            let name = f.to_string_lossy().replace('\\', "/");
            Ok(check_source(&name, &source, rules))
        })
        .collect();
    let mut diags: Vec<Diagnostic> = per_file?.into_iter().flatten().collect();
    sort_diagnostics(&mut diags);
    Ok((diags, files.len()))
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
    render_human(&mut std::io::stdout(), diags, files);
}

fn render_human(w: &mut impl std::io::Write, diags: &[Diagnostic], files: usize) {
    for d in diags {
        let sev = match d.severity {
            Severity::Error => "error",
            Severity::NeedsReview => "needs_review",
            Severity::Warning => "warning",
        };
        let _ = writeln!(w, "{sev}[{}]: {}", d.code, d.message);
        let _ = writeln!(
            w,
            "  --> {}:{}:{}",
            d.location.file, d.location.line, d.location.column
        );
        if let Some(e) = &d.expected {
            let _ = writeln!(w, "  expected: {e}");
        }
        if let Some(f) = &d.found {
            let _ = writeln!(w, "  found: {f}");
        }
        if let Some(h) = &d.help {
            let _ = writeln!(w, "  help: {h}");
        }
        if !d.repro_path.is_empty() {
            let _ = writeln!(w, "  repro: {}", d.repro_path.join(" -> "));
        }
        let _ = writeln!(w);
    }
    let _ = writeln!(w, "checked {files} file(s), {} diagnostic(s)", diags.len());
}

/// Opt-in invocation log for the eval runner (SUI-SPEC-EVAL-LOG): when `SAFEUI_EVAL_LOG` names a
/// file, every `check` appends one JSON line with the exit code and the diagnostic codes.
fn log_eval_run(diags: &[Diagnostic]) {
    let Ok(path) = std::env::var("SAFEUI_EVAL_LOG") else {
        return;
    };
    let mut codes: Vec<&str> = diags.iter().map(|d| d.code.as_str()).collect();
    codes.sort_unstable();
    codes.dedup();
    let line = serde_json::json!({"cmd": "check", "exit": exit_code(diags), "codes": codes});
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = std::io::Write::write_all(&mut f, format!("{line}\n").as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        safeui_rules::parse(
            "version: 1\npalette: [primary]\nspace_steps: [0]\nforbidden_apis: []\nforbidden_props: []\n",
        )
        .unwrap()
    }

    #[test]
    fn hook_ignores_non_ts_and_malformed_input() {
        // SUI-SPEC-CLI-HOOK
        assert_eq!(hook_decision("not json", &rules()), 0);
        assert_eq!(
            hook_decision(r#"{"tool_input":{"file_path":"a.md"}}"#, &rules()),
            0
        );
    }

    #[test]
    fn hook_blocks_with_exit_2_on_errors_and_passes_clean_files() {
        // SUI-SPEC-CLI-HOOK
        let dir = std::env::temp_dir().join("safeui-hook-test");
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("bad.ts");
        let ok = dir.join("ok.ts");
        std::fs::write(&bad, "color('hotpink');").unwrap();
        std::fs::write(&ok, "color('primary');").unwrap();
        let msg = |p: &Path| {
            format!(
                r#"{{"tool_input":{{"file_path":{:?}}}}}"#,
                p.to_str().unwrap()
            )
        };
        assert_eq!(hook_decision(&msg(&bad), &rules()), 2);
        assert_eq!(hook_decision(&msg(&ok), &rules()), 0);
    }
}
