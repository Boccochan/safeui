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
