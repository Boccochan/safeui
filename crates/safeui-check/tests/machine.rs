use safeui_check::check_source;
use safeui_diag::{Diagnostic, Severity};

fn rules() -> safeui_rules::Rules {
    safeui_rules::parse(
        "version: 1\npalette: [primary]\nspace_steps: [0, 1, 2, 3, 4]\nforbidden_apis: []\nforbidden_props: []\nlayers: [base, toast]\n",
    )
    .unwrap()
}

fn run(src: &str) -> Vec<Diagnostic> {
    check_source("m.ts", src, &rules())
}

fn codes(d: &[Diagnostic]) -> Vec<&str> {
    d.iter().map(|x| x.code.as_str()).collect()
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../").to_owned() + rel)
        .unwrap()
}

#[test]
fn bad_example_reports_occlusion_with_repro_path_and_orphan_state() {
    // SUI-SPEC-M-OCCLUSION, SUI-SPEC-M-STATE
    let d = run(&read("examples/dynamic-bad/checkout.ts"));
    assert_eq!(codes(&d), vec!["SUI0100", "SUI0101"]);
    let occ = d.iter().find(|x| x.code == "SUI0100").unwrap();
    assert!(occ
        .message
        .contains("`notice` covers button `pay` in state `toast`"));
    assert_eq!(occ.repro_path, vec!["initial: idle", "pay -> toast"]);
    assert_eq!(occ.severity, Severity::Error);
}

#[test]
fn ok_example_is_clean() {
    // SUI-SPEC-M-OCCLUSION
    assert!(run(&read("examples/dynamic-ok/checkout.ts")).is_empty());
}

#[test]
fn may_cover_allows_intentional_overlap() {
    // SUI-SPEC-M-OCCLUSION
    let src = read("examples/dynamic-bad/checkout.ts")
        .replace("children: []", "mayCover: [\"pay\"], children: []");
    assert_eq!(codes(&run(&src)), vec!["SUI0101"]);
}

#[test]
fn layer_outside_viewport_and_unknown_layer_name() {
    // SUI-SPEC-M-OCCLUSION, SUI-SPEC-M-STATE
    let src = read("examples/dynamic-ok/checkout.ts")
        .replace("width: 200", "width: 500")
        .replace("layer: \"toast\"", "layer: \"popup\"");
    let d = run(&src);
    assert!(codes(&d).contains(&"SUI0106"));
    assert!(codes(&d).contains(&"SUI0104"));
}

#[test]
fn undeclared_target_missing_initial_and_duplicate_ids() {
    // SUI-SPEC-M-STATE
    let src = read("examples/dynamic-ok/checkout.ts")
        .replace("pay: \"toast\"", "pay: \"nowhere\"")
        .replace("initial: \"idle\"", "initial: \"start\"")
        .replace("id: \"title\"", "id: \"pay\"");
    let c = codes(&run(&src)).join(",");
    assert!(c.contains("SUI0102") && c.contains("SUI0103"), "{c}");
}

#[test]
fn non_static_machines_are_needs_review_not_guessed() {
    // SUI-SPEC-M-EXTRACT
    let d = run("const v = makeView(); machine({ id: \"m\", initial: \"a\", states: { a: { view: v, on: {} } } });");
    assert_eq!(codes(&d), vec!["SUI0105"]);
    assert_eq!(d[0].severity, Severity::NeedsReview);
}

#[test]
fn layout_metrics_are_fixed() {
    // SUI-SPEC-M-LAYOUT: "Pay" button is 8*3+32=56 wide; a toast at x=16 overlaps it, one at bottom-end does not.
    let bad = run(&read("examples/dynamic-bad/checkout.ts"));
    let ok = run(&read("examples/dynamic-ok/checkout.ts"));
    assert!(bad.iter().any(|d| d.code == "SUI0100"));
    assert!(ok.iter().all(|d| d.code != "SUI0100"));
}

#[test]
fn const_references_are_resolved_and_still_checked() {
    // SUI-SPEC-M-CONST
    let src = read("examples/dynamic-const/checkout.ts");
    let d = run(&src);
    assert_eq!(codes(&d), vec!["SUI0100"], "{d:?}");
    assert!(d[0].message.contains("`notice` covers button `pay`"));
    // Moving the layer fixes it, proving the const was really evaluated.
    assert!(run(&src.replace("top-start", "bottom-end")).is_empty());
}

#[test]
fn unresolvable_references_stay_needs_review() {
    // SUI-SPEC-M-CONST
    let cases = [
        "let v = text({ id: \"t\", content: \"x\" }); machine({ id: \"m\", initial: \"a\", states: { a: { view: v, on: {} } } });",
        "const a = b; const b = a; machine({ id: \"m\", initial: \"a\", states: { a: { view: a, on: {} } } });",
        "machine({ id: \"m\", initial: \"a\", states: { a: { view: imported, on: {} } } });",
    ];
    for src in cases {
        let d = run(src);
        assert_eq!(codes(&d), vec!["SUI0105"], "{src}: {d:?}");
        assert_eq!(d[0].severity, Severity::NeedsReview);
    }
}

#[test]
fn wide_characters_take_two_cells() {
    // SUI-SPEC-M-LAYOUT
    use safeui_check::machine_check::cells;
    assert_eq!(cells("Order"), 5.0);
    assert_eq!(cells("注文"), 4.0);
}

#[test]
fn buttons_must_send_handled_events() {
    // SUI-SPEC-M-EVENTS
    let src = read("examples/dynamic-ok/checkout.ts")
        .replace("dismiss: \"idle\", pay: \"toast\"", "dismiss: \"idle\"");
    let d = run(&src);
    assert_eq!(codes(&d), vec!["SUI0107"], "{d:?}");
    assert!(d[0].message.contains("button `pay` sends `pay`"));
}

const AFTER_SRC: &str = r#"machine({ id: "m", initial: "a", states: {
  a: { view: text({ id: "t", content: "x" }), on: { go: "b" } },
  b: { view: text({ id: "t", content: "y" }), on: {}, after: { ms: 3000, to: "a" } },
  c: { view: text({ id: "t", content: "z" }), on: {}, after: { ms: 10, to: "b" } },
} });"#;

#[test]
fn after_timeouts_count_for_reachability_and_validate_targets() {
    // SUI-SPEC-M-AFTER
    let d = run(AFTER_SRC);
    assert_eq!(codes(&d), vec!["SUI0101"], "only c is unreachable: {d:?}");
    let bad = run(&AFTER_SRC.replace("to: \"a\"", "to: \"nowhere\""));
    assert!(codes(&bad).contains(&"SUI0102"), "{bad:?}");
    // b is reachable only via `go`; a timeout back from b to a is a legal edge.
    let only_after = run(r#"machine({ id: "m", initial: "a", states: {
          a: { view: text({ id: "t", content: "x" }), on: {}, after: { ms: 5, to: "b" } },
          b: { view: text({ id: "t", content: "y" }), on: {} } } });"#);
    assert!(only_after.is_empty(), "{only_after:?}");
}

#[test]
fn spreading_a_known_const_array_is_supported() {
    // SUI-SPEC-M-CONST
    let src = r#"const rows = [text({ id: "r1", content: "a" }), text({ id: "r2", content: "b" })];
    machine({ id: "m", initial: "a", states: { a: { view: stack({ id: "root", gap: space(1), children: [...rows] }), on: {} } } });"#;
    assert!(run(src).is_empty());
    let bad = r#"machine({ id: "m", initial: "a", states: { a: { view: stack({ id: "root", gap: space(1), children: [...unknown] }), on: {} } } });"#;
    assert_eq!(codes(&run(bad)), vec!["SUI0105"]);
}

#[test]
fn buttons_covered_on_purpose_need_no_handler() {
    // SUI-SPEC-M-EVENTS
    let src = read("examples/dynamic-ok/checkout.ts")
        .replace("dismiss: \"idle\", pay: \"toast\"", "dismiss: \"idle\"")
        .replace(
            "place: \"bottom-end\"",
            "place: \"top-start\", mayCover: [\"pay\"]",
        );
    assert!(run(&src).is_empty(), "{:?}", run(&src));
}
