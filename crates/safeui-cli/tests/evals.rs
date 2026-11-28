use std::path::Path;
use std::process::Command;

fn check(dir: &Path) -> (i32, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new(env!("CARGO_BIN_EXE_safeui"))
        .current_dir(&root)
        .args([
            "check",
            "--rules",
            "examples/rules.yaml",
            "--format",
            "json",
        ])
        .arg(dir)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

#[test]
fn every_eval_task_has_failing_broken_and_passing_fixed() {
    // SUI-SPEC-EVALS
    let tasks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evals/tasks");
    let mut n = 0;
    for entry in std::fs::read_dir(tasks).unwrap() {
        let dir = entry.unwrap().path();
        let rel = |s: &str| {
            Path::new("evals/tasks")
                .join(dir.file_name().unwrap())
                .join(s)
        };
        let expect = std::fs::read_to_string(dir.join("expect.txt")).unwrap();
        let (code, out) = check(&rel("broken"));
        assert_eq!(code, 1, "{dir:?} broken should fail");
        for c in expect.split_whitespace() {
            assert!(out.contains(c), "{dir:?} missing {c}");
        }
        assert_eq!(check(&rel("fixed")).0, 0, "{dir:?} fixed should pass");
        n += 1;
    }
    assert!(n >= 3);
}
