//! End-to-end tests of every subcommand and flag. Added after mutation testing showed that the
//! subcommand dispatch and output modes were largely untested.

use std::io::Write;
use std::process::{Command, Stdio};

fn root() -> &'static str {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../..")
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_in(dir: &str, args: &[&str], stdin: Option<&str>) -> Out {
    let mut child = Command::new(env!("CARGO_BIN_EXE_safeui"))
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(input) = stdin {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    } else {
        drop(child.stdin.take());
    }
    let o = child.wait_with_output().unwrap();
    Out {
        code: o.status.code().unwrap(),
        stdout: String::from_utf8(o.stdout).unwrap(),
        stderr: String::from_utf8(o.stderr).unwrap(),
    }
}

fn run(args: &[&str]) -> Out {
    run_in(root(), args, None)
}

const RULES: &str = "examples/rules.yaml";

#[test]
fn explain_prints_title_why_and_examples_and_rejects_unknown_codes() {
    // SUI-SPEC-CLI-EXPLAIN
    let o = run(&["explain", "SUI0100"]);
    assert_eq!(o.code, 0);
    assert!(
        o.stdout
            .starts_with("SUI0100: layer covers an interactive element"),
        "{}",
        o.stdout
    );
    assert!(o.stdout.contains("bad:") && o.stdout.contains("good:"));
    let bad = run(&["explain", "SUI9999"]);
    assert_eq!(bad.code, 64);
    assert!(bad.stderr.contains("unknown diagnostic code SUI9999"));
}

#[test]
fn rules_and_components_print_json() {
    // SUI-SPEC-CLI-RULES
    let r = run(&["rules", "--rules", RULES]);
    let v: serde_json::Value = serde_json::from_str(&r.stdout).unwrap();
    assert_eq!(v["palette"][0], "primary");
    assert_eq!(v["layers"][3], "toast");
    assert!(v["colors"]["primary"].is_string());
    let c = run(&["components"]);
    let v: serde_json::Value = serde_json::from_str(&c.stdout).unwrap();
    assert!(v["components"].as_array().unwrap().len() >= 6);
}

#[test]
fn rules_check_exits_1_on_contradictions_and_0_when_clean() {
    // SUI-SPEC-RULES-LINT
    let ok = run(&["rules-check", "--rules", RULES]);
    assert_eq!(ok.code, 0);
    assert_eq!(ok.stdout.trim(), r#"{"problems":[]}"#);
    let dir = std::env::temp_dir().join("safeui-rules-check-test");
    std::fs::create_dir_all(&dir).unwrap();
    let bad = dir.join("bad.yaml");
    std::fs::write(
        &bad,
        "version: 1\npalette: [a, a]\nspace_steps: [1]\nforbidden_apis: []\nforbidden_props: []\n",
    )
    .unwrap();
    let o = run(&["rules-check", "--rules", bad.to_str().unwrap()]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("more than once"));
}

#[test]
fn check_supports_human_json_and_sarif_output() {
    // SUI-SPEC-CLI-CHECK, SUI-SPEC-DIAG-SARIF
    let human = run(&[
        "check",
        "--rules",
        RULES,
        "--format",
        "human",
        "examples/dynamic-bad",
    ]);
    assert_eq!(human.code, 1);
    assert!(human
        .stdout
        .contains("error[SUI0100]: layer `notice` covers button `pay`"));
    assert!(human
        .stdout
        .contains("repro: initial: idle -> pay -> toast"));
    assert!(
        human.stdout.contains("checked 1 file(s)"),
        "{}",
        human.stdout
    );
    let sarif = run(&[
        "check",
        "--rules",
        RULES,
        "--format",
        "sarif",
        "examples/dynamic-bad",
    ]);
    let v: serde_json::Value = serde_json::from_str(&sarif.stdout).unwrap();
    assert_eq!(v["version"], "2.1.0");
    assert_eq!(v["runs"][0]["results"][0]["ruleId"], "SUI0100");
    let bad = run(&["check", "--rules", RULES, "--format", "xml", "examples"]);
    assert_eq!(bad.code, 64);
    assert!(run(&["check", "examples"])
        .stderr
        .contains("--rules <file> is required"));
    assert_eq!(run(&[]).code, 64);
    assert_eq!(run(&["nope"]).code, 64);
}

#[test]
fn check_skips_node_modules_and_target_directories() {
    // SUI-SPEC-CLI-CHECK
    let dir = std::env::temp_dir().join("safeui-collect-test");
    let _ = std::fs::remove_dir_all(&dir);
    for sub in ["node_modules", "target", "src"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
        std::fs::write(dir.join(sub).join("a.ts"), "color('hotpink');").unwrap();
    }
    let o = run(&[
        "check",
        "--rules",
        RULES,
        "--format",
        "json",
        dir.to_str().unwrap(),
    ]);
    let v: serde_json::Value = serde_json::from_str(&o.stdout).unwrap();
    let files: Vec<&str> = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["location"]["file"].as_str().unwrap())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].ends_with("src/a.ts"));
}

#[test]
fn hook_blocks_on_errors_ignores_missing_rules_and_clean_files() {
    // SUI-SPEC-CLI-HOOK
    let base = root().replace('\\', "/");
    let bad = format!(r#"{{"tool_input":{{"file_path":"{base}/examples/violations/bad.ts"}}}}"#);
    let blocked = run_in(root(), &["hook", "--rules", RULES], Some(&bad));
    assert_eq!(blocked.code, 2);
    assert!(blocked.stderr.contains("SUI0001"), "{}", blocked.stderr);
    let clean = format!(r#"{{"tool_input":{{"file_path":"{base}/examples/clean/ok.ts"}}}}"#);
    assert_eq!(
        run_in(root(), &["hook", "--rules", RULES], Some(&clean)).code,
        0
    );
    // No rules file in the working directory: the hook stays silent.
    let empty = std::env::temp_dir().join("safeui-hook-empty");
    std::fs::create_dir_all(&empty).unwrap();
    let o = run_in(empty.to_str().unwrap(), &["hook"], Some(&bad));
    assert_eq!((o.code, o.stderr.as_str()), (0, ""));
}

#[test]
fn mcp_server_answers_initialize_tools_and_parse_errors() {
    // SUI-SPEC-MCP
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
        "not json",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_component_spec"}}"#,
    ]
    .join("\n");
    let o = run_in(root(), &["mcp", "--rules", RULES], Some(&input));
    assert_eq!(o.code, 0);
    let lines: Vec<serde_json::Value> = o
        .stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 3, "{}", o.stdout);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "safeui");
    assert_eq!(lines[1]["error"]["code"], -32700);
    assert_eq!(lines[2]["id"], 2);
}

#[test]
fn diff_subcommand_flags_derived_moves_and_sets_the_exit_code() {
    // SUI-SPEC-DIFF
    let dir = std::env::temp_dir().join("safeui-diff-cli-test");
    std::fs::create_dir_all(&dir).unwrap();
    let layout = |name: &str, root_x: f64, kid_x: f64| {
        let json = serde_json::json!({"states": [{"file": "f.ts", "machine": "m", "state": "s", "nodes": [
            {"id": "root", "parent": null, "x": root_x, "y": 0.0, "w": 50.0, "h": 50.0},
            {"id": "kid", "parent": "root", "x": kid_x, "y": 0.0, "w": 5.0, "h": 5.0}
        ]}]});
        let p = dir.join(name);
        std::fs::write(&p, json.to_string()).unwrap();
        p.to_string_lossy().into_owned()
    };
    let before = layout("before.json", 0.0, 5.0);
    let same = layout("same.json", 0.0, 5.0);
    let moved = layout("moved.json", 10.0, 15.0);
    let ids = |args: &[&str]| -> (i32, Vec<String>) {
        let o = run(args);
        let v: serde_json::Value = serde_json::from_str(&o.stdout).unwrap();
        let ids = v["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap().to_string())
            .collect();
        (o.code, ids)
    };
    assert_eq!(ids(&["diff", &before, &same]), (0, vec![]));
    // Both nodes moved by +10 in x: only the parent is a root cause by default.
    assert_eq!(
        ids(&["diff", &before, &moved]),
        (1, vec!["root".to_string()])
    );
    assert_eq!(
        ids(&["diff", &before, &moved, "--all"]),
        (1, vec!["kid".to_string(), "root".to_string()])
    );
    assert_eq!(run(&["diff", &before]).code, 64);
}

#[test]
fn usage_guide_example_passes_the_checker() {
    // SUI-SPEC-DOC-GUIDE
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let guide = std::fs::read_to_string(root.join("docs/guide.md")).unwrap();
    assert!(guide.contains("examples/guide/newsletter.ts"));
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_safeui"))
        .current_dir(&root)
        .args(["check", "--rules", "safeui.rules.yaml", "examples/guide"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn the_two_rules_files_are_identical() {
    // SUI-SPEC-RULES-SYNC
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let a = std::fs::read_to_string(root.join("safeui.rules.yaml")).unwrap();
    let b = std::fs::read_to_string(root.join("examples/rules.yaml")).unwrap();
    assert_eq!(a.replace("\r\n", "\n"), b.replace("\r\n", "\n"));
}

#[test]
fn renderer_scripts_strip_typescript_annotations() {
    // SUI-SPEC-ORACLE-TS
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for f in ["gallery.mjs", "review.mjs", "run.mjs"] {
        let src = std::fs::read_to_string(root.join("tools/oracle").join(f)).unwrap();
        assert!(
            src.contains("stripTypeScriptTypes"),
            "{f} must strip type annotations"
        );
        assert!(
            !src.contains("readFileSync(file, \"utf8\"))(...names"),
            "{f} still evaluates raw source"
        );
    }
}

#[test]
fn trust_lists_the_islands_of_the_app() {
    // SUI-SPEC-M-ISLAND
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_safeui"))
        .args([
            "trust",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../examples/screens/map-island.ts"
            ),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["summary"]["islands"], 1);
    assert_eq!(v["summary"]["with_contract_test"], 1);
    assert_eq!(v["islands"][0]["component"], "map");
}

#[test]
fn a_ledger_entry_turns_a_needs_review_finding_into_a_reviewed_warning() {
    // SUI-SPEC-M-LEDGER
    let dir = std::env::temp_dir().join(format!("safeui-ledger-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rules = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/rules.yaml");
    // an island with no contract test is needs_review (SUI0153)
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/screens/map-island.ts"
    ))
    .unwrap()
    .replace(", tested: \"tests/map.contract.ts\"", "");
    let file = dir.join("map.ts");
    std::fs::write(&file, &src).unwrap();
    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_safeui"))
            .args(args)
            .output()
            .unwrap()
    };
    let f = file.to_str().unwrap();
    let plain = run(&["check", "--rules", rules, f]);
    assert_eq!(plain.status.code(), Some(2), "needs_review exits 2");
    let tpl: serde_json::Value =
        serde_json::from_slice(&run(&["ledger-template", "--rules", rules, f]).stdout).unwrap();
    assert_eq!(tpl.as_array().unwrap().len(), 1);
    let key = tpl[0]["key"].as_str().unwrap().to_string();
    let ledger = dir.join("ledger.json");
    // an entry without a reviewer is refused
    std::fs::write(
        &ledger,
        format!("[{{\"key\":\"{key}\",\"reviewer\":\"\",\"note\":\"x\"}}]"),
    )
    .unwrap();
    assert_eq!(
        run(&[
            "check",
            "--rules",
            rules,
            "--ledger",
            ledger.to_str().unwrap(),
            f
        ])
        .status
        .code(),
        Some(64)
    );
    // a real entry: reviewed, exit 0
    std::fs::write(&ledger, format!("[{{\"key\":\"{key}\",\"reviewer\":\"human\",\"note\":\"map vendor is covered by e2e\"}}]")).unwrap();
    let ok = run(&[
        "check",
        "--rules",
        rules,
        "--ledger",
        ledger.to_str().unwrap(),
        f,
    ]);
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stdout)
    );
    assert!(String::from_utf8_lossy(&ok.stdout)
        .contains("reviewed by human: map vendor is covered by e2e"));
    // editing the file brings the finding back
    std::fs::write(&file, format!("{src}\n// changed\n")).unwrap();
    assert_eq!(
        run(&[
            "check",
            "--rules",
            rules,
            "--ledger",
            ledger.to_str().unwrap(),
            f
        ])
        .status
        .code(),
        Some(2)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn contract_test_compares_a_recording_with_the_declared_responses() {
    // SUI-SPEC-M-CONTRACT
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let screen = format!("{root}examples/screens/todo-resource.ts");
    let good = format!("{root}examples/contracts/todos.recorded.json");
    let run = |rec: &str| {
        std::process::Command::new(env!("CARGO_BIN_EXE_safeui"))
            .args(["contract-test", rec, &screen])
            .output()
            .unwrap()
    };
    let ok = run(&good);
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stdout)
    );
    // the service drifted: `items` became an object, a key vanished, a status is new, a request is unknown
    let dir = std::env::temp_dir().join(format!("safeui-contract-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let bad = dir.join("bad.json");
    std::fs::write(
        &bad,
        r#"[
          { "request": "GET /api/todos", "status": 200, "body": { "items": { "a": 1 } } },
          { "request": "GET /api/todos", "status": 401, "body": { "message": "expired" } },
          { "request": "GET /api/todos", "status": 418, "body": {} },
          { "request": "GET /api/other", "status": 200, "body": {} }
        ]"#,
    )
    .unwrap();
    let r = run(bad.to_str().unwrap());
    assert_eq!(r.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&r.stdout).unwrap();
    let text = v["findings"].to_string();
    assert!(text.contains("is not of type"), "{text}");
    assert!(text.contains("body.error is missing"), "{text}");
    assert!(
        text.contains("declares no response with this status"),
        "{text}"
    );
    assert!(text.contains("no resource declares this request"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn contract_test_validates_recorded_bodies_against_the_declared_json_schema() {
    // SUI-SPEC-M-SCHEMA
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let screen = format!("{root}examples/screens/todo-resource.ts");
    let dir = std::env::temp_dir().join(format!("safeui-schema-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rec = dir.join("rec.json");
    // the shape of the example holds (an array of strings) but the schema is stricter: a 15 character title
    std::fs::write(&rec, r#"[{ "request": "GET /api/todos", "status": 200, "body": { "items": ["a title that is too long"] } }]"#).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_safeui"))
        .args(["contract-test", rec.to_str().unwrap(), &screen])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("schema:") && text.contains("/items/0"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_showcase_recording_matches_its_contract() {
    // SUI-SPEC-M-SHOWCASE
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_safeui"))
        .args([
            "contract-test",
            &format!("{root}examples/contracts/products.recorded.json"),
            &format!("{root}examples/apps3/showcase.ts"),
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}
