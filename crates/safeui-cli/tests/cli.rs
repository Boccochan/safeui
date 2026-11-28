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
