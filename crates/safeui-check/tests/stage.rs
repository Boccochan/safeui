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

fn session_with(fns: &str) -> safeui_check::stage::Session {
    let src = format!("{fns}\n{SRC}");
    safeui_check::stage::stage_session("m.ts", &src).unwrap().1
}

fn any_output(_: &str, _: &str) -> Option<String> {
    None
}

#[test]
fn sui_spec_m_fn_pure_function_is_proven_over_its_domain() {
    use safeui_check::stage::Assurance;
    let s = session_with("const inc = fn((n: number) => Math.min(9, n + 1));");
    let inputs: Vec<String> = (0..=9).map(|n| format!("[{n}]")).collect();
    let in_range = |_: &str, out: &str| {
        let v: f64 = out.parse().unwrap();
        (!(0.0..=9.0).contains(&v)).then(|| "outside 0..9".to_string())
    };
    let r = s.check_fn(0, &inputs, true, &in_range);
    assert_eq!(r.violation, None);
    assert_eq!((r.assurance, r.inputs_run), (Assurance::Proven, 10));
    assert_eq!(s.call(0, "[3]").unwrap(), "4");
}

#[test]
fn sui_spec_m_fn_reports_the_input_that_breaks_a_function() {
    let range = |_: &str, out: &str| {
        let v: f64 = out.parse().unwrap();
        (!(0.0..=9.0).contains(&v)).then(|| "outside 0..9".to_string())
    };
    // out of range on the last input
    let s = session_with("const inc = fn((n: number) => n + 1);");
    let inputs: Vec<String> = (0..=9).map(|n| format!("[{n}]")).collect();
    let v = s.check_fn(0, &inputs, true, &range).violation.unwrap();
    assert_eq!(v.input, "[9]");
    assert!(v.what.contains("outside 0..9"), "{}", v.what);
    // throws
    let s = session_with(
        "const f = fn((n: number) => { if (n === 2) throw new Error('boom'); return n; });",
    );
    let v = s
        .check_fn(0, &["[1]".into(), "[2]".into()], true, &any_output)
        .violation
        .unwrap();
    assert_eq!(v.input, "[2]");
    assert!(v.what.contains("boom"), "{}", v.what);
    // not deterministic across calls (state smuggled through a closure)
    let s = session_with("let k = 0; const f = fn((n: number) => n + k++);");
    let v = s
        .check_fn(0, &["[1]".into()], true, &any_output)
        .violation
        .unwrap();
    assert!(v.what.contains("not deterministic"), "{}", v.what);
    // mutation of the input throws (inputs are frozen, code is strict)
    let s = session_with("const f = fn((o: { a: number }) => { o.a = 2; return o; });");
    let v = s
        .check_fn(0, &["[{\"a\":1}]".into()], true, &any_output)
        .violation
        .unwrap();
    assert!(v.what.contains("threw"), "{}", v.what);
    // an endless loop hits the per-call budget, and the session still works afterwards
    let s = session_with(
        "const f = fn((n: number) => { while (true) {} });\nconst g = fn((n: number) => n);",
    );
    let v = s
        .check_fn(0, &["[1]".into()], true, &any_output)
        .violation
        .unwrap();
    assert!(v.what.contains("step budget"), "{}", v.what);
    assert_eq!(s.call(1, "[5]").unwrap(), "5");
}
