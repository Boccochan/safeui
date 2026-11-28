//! `cargo xtask evals` — runs the live eval tasks in fresh headless agents and measures them
//! (SUI-SPEC-EVAL-RUNNER). Costs real money: it only runs with `--yes`.

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Opts {
    yes: bool,
    runs: u32,
    tasks: Vec<String>,
    budget: f64,
    model: Option<String>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        yes: false,
        runs: 1,
        tasks: vec![],
        budget: 1.0,
        model: None,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--yes" => o.yes = true,
            "--runs" => {
                o.runs = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--runs needs a number")?
            }
            "--tasks" => {
                o.tasks = it
                    .next()
                    .ok_or("--tasks needs a comma separated list")?
                    .split(',')
                    .map(String::from)
                    .collect()
            }
            "--budget-usd" => {
                o.budget = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--budget-usd needs a number")?
            }
            "--model" => o.model = Some(it.next().ok_or("--model needs a name")?.clone()),
            other => return Err(format!("unknown option {other}")),
        }
    }
    Ok(o)
}

fn task_names(root: &Path, filter: &[String]) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root.join("evals/live"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            (p.extension().and_then(|x| x.to_str()) == Some("md"))
                .then(|| p.file_stem().unwrap().to_string_lossy().into_owned())
        })
        .filter(|n| filter.is_empty() || filter.contains(n))
        .collect();
    names.sort();
    names
}

fn prompt(task: &str, description: &str, workdir: &str, bin: &str) -> String {
    format!(
        "You are an AI coding agent evaluating a new UI library called SafeUI.\n\
Work ONLY inside the repository you are started in. Write exactly one file: {workdir}/app.ts. \
Do NOT read crates/, examples/, evals/, docs/ or any Rust source, and do not look at other \
.eval-runs directories (that would leak answers and invalidate the evaluation).\n\n\
Allowed knowledge: the TypeScript library in packages/ui/src (tokens.ts, view.ts, machine.ts) and the \
CLI `{bin}` with subcommands `check --rules safeui.rules.yaml [--format json] <path>`, \
`explain <CODE>`, `rules --rules safeui.rules.yaml`, `components`.\n\n\
The file is a plain script (no imports/exports); the constructors machine, stack, row, text, \
button, input, toggle, select, progress, image, icon, layer, int, choice, val, space, radius, color are globals when checked. Declare views as literals, top-level consts \
or pure helper functions. Use the palette from the rules so the screen looks designed. Do NOT edit \
safeui.rules.yaml and do not weaken checks.\n\n\
TASK ({task}):\n{description}\n\n\
PROCESS: write the file, run the checker, read the diagnostics, fix, and repeat until `check` exits 0 \
with no diagnostics (exit code 2 means needs_review items remain: resolve them). When done, reply \
with a short report: number of check runs, diagnostic codes met, anything the library lacked or confused you."
    )
}

fn json_check(root: &Path, bin: &str, file: &str) -> (i32, Vec<String>) {
    let out = Command::new(bin)
        .current_dir(root)
        .args([
            "check",
            "--rules",
            "safeui.rules.yaml",
            "--format",
            "json",
            file,
        ])
        .output();
    let Ok(out) = out else { return (-1, vec![]) };
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    let mut codes: Vec<String> = v["diagnostics"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| d["code"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    codes.sort();
    codes.dedup();
    (out.status.code().unwrap_or(-1), codes)
}

fn read_log(path: &Path) -> (usize, Vec<String>) {
    let text = fs::read_to_string(path).unwrap_or_default();
    let mut runs = 0;
    let mut codes = std::collections::BTreeSet::new();
    for l in text.lines() {
        if let Ok(v) = serde_json::from_str::<Value>(l) {
            runs += 1;
            for c in v["codes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                codes.insert(c.to_string());
            }
        }
    }
    (runs, codes.into_iter().collect())
}

pub fn run(args: &[String], root: &Path) -> ExitCode {
    let o = match parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("evals: {e}\nusage: cargo xtask evals --yes [--runs N] [--tasks a,b] [--budget-usd X] [--model M]");
            return ExitCode::from(2);
        }
    };
    let tasks = task_names(root, &o.tasks);
    if tasks.is_empty() {
        eprintln!("evals: no tasks in evals/live match");
        return ExitCode::from(2);
    }
    let total = tasks.len() as u32 * o.runs;
    println!(
        "evals: {} task(s) x {} run(s) = {total} agent run(s), budget cap ${:.2} each (up to ${:.2} total)",
        tasks.len(),
        o.runs,
        o.budget,
        o.budget * f64::from(total)
    );
    if !o.yes {
        println!(
            "This calls a paid model through `claude -p`. Re-run with --yes to start. Tasks: {}",
            tasks.join(", ")
        );
        return ExitCode::SUCCESS;
    }
    let build = Command::new("cargo")
        .args(["build", "-q", "-p", "safeui-cli"])
        .current_dir(root)
        .status();
    if !matches!(build, Ok(s) if s.success()) {
        eprintln!("evals: could not build safeui-cli");
        return ExitCode::from(1);
    }
    let bin = if cfg!(windows) {
        "./target/debug/safeui.exe"
    } else {
        "./target/debug/safeui"
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let out: PathBuf = root.join(format!(".eval-runs/{stamp}"));
    let mut rows: Vec<Value> = Vec::new();
    for task in &tasks {
        let description =
            fs::read_to_string(root.join(format!("evals/live/{task}.md"))).unwrap_or_default();
        for n in 1..=o.runs {
            let name = format!("{task}-{n}");
            let dir = out.join(&name);
            let _ = fs::create_dir_all(&dir);
            let rel = format!(".eval-runs/{stamp}/{name}");
            let log = dir.join("checks.jsonl");
            let mut cmd = Command::new("claude");
            cmd.current_dir(root)
                .env("SAFEUI_EVAL_LOG", &log)
                .args(["-p", &prompt(task, &description, &rel, bin)])
                .args([
                    "--output-format",
                    "json",
                    "--allowedTools",
                    "Bash,Read,Write,Edit,Glob,Grep",
                ])
                .args([
                    "--permission-mode",
                    "acceptEdits",
                    "--no-session-persistence",
                ])
                .args(["--max-budget-usd", &o.budget.to_string()]);
            if let Some(m) = &o.model {
                cmd.args(["--model", m]);
            }
            println!("==> {name}");
            let started = Instant::now();
            let output = cmd.output();
            let wall = started.elapsed().as_secs_f64();
            let (stdout, spawn_err) = match output {
                Ok(o) => (o.stdout, None),
                Err(e) => (vec![], Some(e.to_string())),
            };
            let _ = fs::write(dir.join("claude.json"), &stdout);
            let meta: Value = serde_json::from_slice(&stdout).unwrap_or(Value::Null);
            let app = format!("{rel}/app.ts");
            let exists = root.join(&app).exists();
            let (exit, final_codes) = if exists {
                json_check(root, bin, &app)
            } else {
                (-1, vec![])
            };
            let (check_runs, met_codes) = read_log(&log);
            let passed = exists && exit == 0;
            if passed {
                gallery(root, bin, &app, &dir);
            }
            rows.push(json!({
                "task": task, "run": n, "passed": passed, "final_exit": exit,
                "final_codes": final_codes, "check_runs": check_runs, "codes_met": met_codes,
                "cost_usd": meta["total_cost_usd"], "turns": meta["num_turns"],
                "duration_s": meta["duration_ms"].as_f64().map_or(wall, |m| m / 1000.0),
                "agent_error": meta["is_error"], "spawn_error": spawn_err,
            }));
            println!(
                "    passed={passed} check_runs={check_runs} cost={}",
                meta["total_cost_usd"]
            );
        }
    }
    write_report(&out, &rows);
    println!("evals: results in {}", out.join("results.md").display());
    ExitCode::SUCCESS
}

fn gallery(root: &Path, bin: &str, app: &str, dir: &Path) {
    let layout = Command::new(bin)
        .current_dir(root)
        .args(["layout", "--rules", "safeui.rules.yaml", app])
        .output();
    let Ok(layout) = layout else { return };
    let json_path = dir.join("layout.json");
    if fs::write(&json_path, layout.stdout).is_err() {
        return;
    }
    let _ = Command::new("node")
        .current_dir(root)
        .args([
            "--experimental-strip-types",
            "--no-warnings",
            "tools/oracle/gallery.mjs",
        ])
        .arg(&json_path)
        .arg(dir.join("gallery"))
        .status();
}

fn write_report(out: &Path, rows: &[Value]) {
    let _ = fs::write(
        out.join("results.json"),
        serde_json::to_string_pretty(rows).unwrap_or_default(),
    );
    let passed = rows.iter().filter(|r| r["passed"] == true).count();
    let total_cost: f64 = rows.iter().filter_map(|r| r["cost_usd"].as_f64()).sum();
    let mut md = format!(
        "# safeui eval run\n\npassed {passed}/{} | total cost ${total_cost:.2}\n\n| task | run | passed | check runs | codes met | turns | cost $ | seconds |\n|---|---|---|---|---|---|---|---|\n",
        rows.len()
    );
    for r in rows {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {:.0} |\n",
            r["task"].as_str().unwrap_or(""),
            r["run"],
            if r["passed"] == true { "yes" } else { "NO" },
            r["check_runs"],
            r["codes_met"].as_array().map_or(String::new(), |a| a
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")),
            r["turns"],
            r["cost_usd"]
                .as_f64()
                .map_or("?".to_string(), |c| format!("{c:.2}")),
            r["duration_s"].as_f64().unwrap_or(0.0),
        ));
    }
    let _ = fs::write(out.join("results.md"), md);
}
