use std::fs;
use std::path::Path;
use std::process::Command;

fn safeui(args: &[&str]) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Command::new(env!("CARGO_BIN_EXE_safeui"))
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
        .stdout
}

/// tools/oracle/review.mjs reads these exact JSON fields; this keeps the CLI output and the
/// page generator in sync (SUI-SPEC-REVIEW).
#[test]
fn diff_and_check_json_carry_the_fields_the_review_page_reads() {
    // SUI-SPEC-REVIEW
    let dir = std::env::temp_dir().join("safeui-review-contract");
    fs::create_dir_all(&dir).unwrap();
    let before = dir.join("before.ts");
    let after = dir.join("after.ts");
    let src = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/dynamic-bad/checkout.ts"),
    )
    .unwrap();
    fs::write(&before, &src).unwrap();
    fs::write(&after, src.replace("top-start", "bottom-end")).unwrap();

    let layout = |p: &Path| {
        let out = safeui(&[
            "layout",
            "--rules",
            "examples/rules.yaml",
            p.to_str().unwrap(),
        ]);
        let f = p.with_extension("json");
        fs::write(&f, out).unwrap();
        f
    };
    let (b, a) = (layout(&before), layout(&after));
    let diff: serde_json::Value = serde_json::from_slice(&safeui(&[
        "diff",
        b.to_str().unwrap(),
        a.to_str().unwrap(),
        "--all",
    ]))
    .unwrap();
    let c = &diff["changes"][0];
    for k in [
        "change", "derived", "machine", "state", "id", "before", "after", "file",
    ] {
        assert!(!c[k].is_null(), "diff change lacks {k}: {c}");
    }
    let check: serde_json::Value = serde_json::from_slice(&safeui(&[
        "check",
        "--rules",
        "examples/rules.yaml",
        "--format",
        "json",
        before.to_str().unwrap(),
    ]))
    .unwrap();
    let d = &check["diagnostics"][0];
    for k in ["code", "severity", "message", "location"] {
        assert!(!d[k].is_null(), "diagnostic lacks {k}");
    }
    let js = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/oracle/review.mjs"),
    )
    .unwrap();
    for k in [
        "c.derived",
        "c.before",
        "c.after",
        "d.severity",
        "d.location.file",
    ] {
        assert!(js.contains(k), "review.mjs no longer reads {k}");
    }
}

#[test]
fn ci_workflow_reads_the_summary_fields_the_review_script_writes() {
    // SUI-SPEC-REVIEW-CI
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let js = fs::read_to_string(root.join("tools/oracle/review.mjs")).unwrap();
    let yml = fs::read_to_string(root.join(".github/workflows/review.yml")).unwrap();
    for field in [
        "changed_states",
        "changes",
        "derived",
        "needs_review",
        "errors",
    ] {
        assert!(js.contains(field), "review.mjs does not write {field}");
        assert!(
            yml.contains(&format!("s.{field}")) || yml.contains(&format!(".{field}")),
            "review.yml does not read {field}"
        );
    }
    assert!(
        yml.contains("safeui-review"),
        "sticky comment marker / artifact name"
    );
    assert!(yml.contains("SAFEUI_STRICT_REVIEW"));
    assert!(yml.contains("pull_request"));
}
