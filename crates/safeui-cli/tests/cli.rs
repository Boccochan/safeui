use std::process::Command;

fn run(args: &[&str]) -> (i32, String) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let out = Command::new(env!("CARGO_BIN_EXE_safeui"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

#[test]
fn clean_example_passes() {
    // SUI-SPEC-CLI-CHECK
    let (code, _) = run(&["check", "--rules", "examples/rules.yaml", "examples/clean"]);
    assert_eq!(code, 0);
}

#[test]
fn violations_fail_with_expected_codes() {
    // SUI-SPEC-CLI-CHECK
    let (code, out) = run(&[
        "check",
        "--rules",
        "examples/rules.yaml",
        "--format",
        "json",
        "examples/violations",
    ]);
    assert_eq!(code, 1);
    for c in ["SUI0001", "SUI0002", "SUI0003", "SUI0004"] {
        assert!(out.contains(c), "missing {c} in {out}");
    }
}

#[test]
fn output_is_identical_across_runs_and_path_order() {
    // SUI-SPEC-DIAG-ORDER
    let args = |a: &'static str, b: &'static str| {
        run(&[
            "check",
            "--rules",
            "examples/rules.yaml",
            "--format",
            "json",
            a,
            b,
        ])
        .1
    };
    let first = args("examples/violations", "examples/clean");
    assert_eq!(first, args("examples/clean", "examples/violations"));
    assert_eq!(first, args("examples/violations", "examples/clean"));
}

#[test]
fn layout_subcommand_reports_predicted_rectangles() {
    // SUI-SPEC-ORACLE
    let (code, out) = run(&[
        "layout",
        "--rules",
        "examples/rules.yaml",
        "examples/dynamic-ok",
    ]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["viewport"]["width"], 360);
    let toast = &v["states"][1];
    assert_eq!(toast["state"], "toast");
    let notice = toast["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "notice")
        .unwrap();
    assert_eq!(
        (notice["x"].as_f64(), notice["y"].as_f64()),
        (Some(144.0), Some(564.0))
    );
}

#[test]
fn output_is_identical_for_any_thread_count() {
    // SUI-SPEC-DIAG-ORDER
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let with_threads = |n: &str| {
        Command::new(env!("CARGO_BIN_EXE_safeui"))
            .current_dir(root)
            .env("RAYON_NUM_THREADS", n)
            .args([
                "check",
                "--rules",
                "examples/rules.yaml",
                "--format",
                "json",
                "examples",
                "evals",
            ])
            .output()
            .unwrap()
            .stdout
    };
    let one = with_threads("1");
    assert!(!one.is_empty());
    for n in ["2", "8"] {
        assert_eq!(one, with_threads(n), "threads={n}");
    }
}

#[test]
fn eval_log_is_opt_in_and_records_exit_and_codes() {
    // SUI-SPEC-EVAL-LOG
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let log = std::env::temp_dir().join("safeui-eval-log-test.jsonl");
    let _ = std::fs::remove_file(&log);
    let run = |env_on: bool, path: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_safeui"));
        c.current_dir(root)
            .args(["check", "--rules", "examples/rules.yaml", path]);
        if env_on {
            c.env("SAFEUI_EVAL_LOG", &log);
        }
        c.output().unwrap();
    };
    run(false, "examples/clean");
    assert!(!log.exists(), "no log without the variable");
    run(true, "examples/violations");
    run(true, "examples/clean");
    let text = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["exit"], 1);
    assert_eq!(
        lines[0]["codes"],
        serde_json::json!(["SUI0001", "SUI0002", "SUI0003", "SUI0004"])
    );
    assert_eq!(lines[1]["exit"], 0);
}

#[test]
fn at_least_ten_live_eval_tasks_exist_and_describe_states() {
    // SUI-SPEC-EVAL-RUNNER
    let dir = std::path::Path::new(root_dir()).join("evals/live");
    let tasks: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().collect();
    assert!(tasks.len() >= 10, "only {} live tasks", tasks.len());
    for t in tasks {
        let text = std::fs::read_to_string(t.path()).unwrap();
        assert!(text.len() > 80, "{:?} is too short to be a task", t.path());
    }
}

fn root_dir() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../..")
}

#[test]
fn project_rules_file_is_the_same_as_the_example_rules() {
    // SUI-SPEC-RULES-SYNC
    let read = |p: &str| {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(p),
        )
        .unwrap()
        .replace("\r\n", "\n")
    };
    assert_eq!(read("safeui.rules.yaml"), read("examples/rules.yaml"));
}
