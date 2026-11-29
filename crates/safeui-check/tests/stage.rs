use safeui_check::staged_machines;

fn read(rel: &str) -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../").to_owned() + rel)
        .unwrap()
        .replace("\r\n", "\n")
}

fn ts_files(dir: &str) -> Vec<String> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(dir);
    assert!(root.is_dir(), "{} is not a directory", root.display());
    let mut out: Vec<String> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "ts"))
        .map(|p| format!("{dir}/{}", p.file_name().unwrap().to_string_lossy()))
        .collect();
    out.sort();
    out
}

#[test]
fn every_example_stages_and_declares_machines() {
    // SUI-SPEC-STAGE: the staged IR replaced the static evaluator (retired after the differential gate)
    let mut checked = 0;
    let mut failures = Vec::new();
    for dir in [
        "examples/screens",
        "examples/guide",
        "examples/clean",
        "examples/dynamic-ok",
        "examples/dynamic-bad",
        "examples/dynamic-layers",
        "examples/dynamic-cjk",
        "examples/dynamic-const",
        "examples/apps",
        "examples/apps2",
        "examples/probe",
    ] {
        for f in ts_files(dir) {
            match staged_machines(&f, &read(&f)) {
                Ok(_) => checked += 1,
                Err(e) => failures.push(format!("{f}: {} (at {})", e.message, e.offset)),
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:
{}",
        failures.len(),
        failures.join(
            "
"
        )
    );
    assert!(checked > 30, "only {checked} files checked");
}

const SRC: &str = r#"import { machine, stack, text, space } from "@safeui/ui";
export const m = machine({ id: "m", initial: "a", states: { a: { view: stack({ id: "root", padding: space(1), gap: space(1), children: [text({ id: "t", content: "x" })] }), on: {} } } });
"#;

#[test]
fn sui_spec_stage_is_deterministic() {
    let a = format!("{:?}", staged_machines("m.ts", SRC).unwrap());
    let b = format!("{:?}", staged_machines("m.ts", SRC).unwrap());
    assert_eq!(a, b);
}

#[test]
fn sui_spec_stage_bans_ambient_apis() {
    for bad in [
        "Date.now()",
        "eval('1')",
        "new Function('return 1')()",
        "Math.random()",
        "new Intl.NumberFormat()",
    ] {
        let src = format!("const x = {bad};\n{SRC}");
        assert!(
            staged_machines("m.ts", &src).is_err(),
            "{bad} must fail staging"
        );
    }
}

#[test]
fn sui_spec_stage_has_a_step_budget() {
    let src = format!("while (true) {{}}\n{SRC}");
    let e = staged_machines("m.ts", &src).unwrap_err();
    assert!(e.message.contains("step budget"), "{}", e.message);
}
