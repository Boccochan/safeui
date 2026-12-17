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
    // a Windows checkout has CRLF; the tests edit the sources with LF patterns
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../").to_owned() + rel)
        .unwrap()
        .replace("\r\n", "\n")
}

#[test]
fn bad_example_reports_occlusion_with_repro_path_and_orphan_state() {
    // SUI-SPEC-M-OCCLUSION, SUI-SPEC-M-STATE
    let d = run(&read("examples/dynamic-bad/checkout.ts"));
    assert_eq!(codes(&d), vec!["SUI0100", "SUI0100", "SUI0101"]);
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
    let src = read("examples/dynamic-bad/checkout.ts").replace(
        "children: []",
        "mayCover: [\"pay\", \"title\"], children: []",
    );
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
fn a_script_that_throws_is_a_staging_error_not_a_guess() {
    // SUI-SPEC-M-EXTRACT, SUI-SPEC-STAGE-CHECK
    let d = run("const v = makeView(); machine({ id: \"m\", initial: \"a\", states: { a: { view: v, on: {} } } });");
    assert_eq!(codes(&d), vec!["SUI0130"]);
    assert_eq!(d[0].severity, Severity::Error);
    assert!(d[0].message.contains("makeView"), "{d:?}");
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
    assert_eq!(codes(&d), vec!["SUI0100", "SUI0100"], "{d:?}");
    assert!(d[0].message.contains("`notice` covers button `pay`"));
    assert!(d[1].message.contains("`notice` covers text `title`"));
    // Moving the layer fixes it, proving the const was really evaluated.
    assert!(run(&src.replace("top-start", "bottom-end")).is_empty());
}

#[test]
fn unresolvable_references_fail_staging_and_let_bindings_work() {
    // SUI-SPEC-M-CONST, SUI-SPEC-STAGE
    // a `let` binding is ordinary JavaScript once the file is executed
    let ok = "let v = text({ id: \"t\", content: \"x\" }); machine({ id: \"m\", initial: \"a\", states: { a: { view: v, on: {} } } });";
    assert!(run(ok).is_empty(), "{:?}", run(ok));
    let cases = [
        "const a = b; const b = a; machine({ id: \"m\", initial: \"a\", states: { a: { view: a, on: {} } } });",
        "machine({ id: \"m\", initial: \"a\", states: { a: { view: imported, on: {} } } });",
    ];
    for src in cases {
        let d = run(src);
        assert_eq!(codes(&d), vec!["SUI0130"], "{src}: {d:?}");
        assert_eq!(d[0].severity, Severity::Error);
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
    assert_eq!(codes(&run(bad)), vec!["SUI0130"]);
}

#[test]
fn buttons_covered_on_purpose_need_no_handler() {
    // SUI-SPEC-M-EVENTS
    let src = read("examples/dynamic-ok/checkout.ts")
        .replace("dismiss: \"idle\", pay: \"toast\"", "dismiss: \"idle\"")
        .replace(
            "place: \"bottom-end\"",
            "place: \"top-start\", mayCover: [\"pay\", \"title\"]",
        );
    assert!(run(&src).is_empty(), "{:?}", run(&src));
}

fn screen(name: &str) -> String {
    read(&format!("examples/screens/{name}.ts"))
}

fn rules_with_layers() -> safeui_rules::Rules {
    safeui_rules::parse(&read("examples/rules.yaml")).unwrap()
}

#[test]
fn real_screens_are_clean() {
    // SUI-SPEC-M-LAYER-BOX
    for s in ["login", "confirm", "profile"] {
        let d = check_source(&format!("{s}.ts"), &screen(s), &rules_with_layers());
        assert!(d.is_empty(), "{s}: {d:?}");
    }
}

#[test]
fn text_and_inputs_can_be_covered_too() {
    // SUI-SPEC-M-LAYER-BOX
    let src = screen("login").replace("place: \"bottom-end\"", "place: \"top-start\"");
    let d = check_source("login.ts", &src, &rules_with_layers());
    let msgs: Vec<_> = d.iter().map(|x| x.message.clone()).collect();
    assert!(
        msgs.iter().any(|m| m.contains("covers text `title`")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("covers input `email`")),
        "{msgs:?}"
    );
}

#[test]
fn scrim_and_may_cover_all_cover_everything_on_purpose() {
    // SUI-SPEC-M-LAYER-BOX
    let confirm = screen("confirm");
    assert!(check_source("c.ts", &confirm, &rules_with_layers()).is_empty());
    let no_scrim = confirm
        .replace("scrim: true,", "")
        .replace("place: \"center\"", "place: \"top-start\"");
    let d = check_source("c.ts", &no_scrim, &rules_with_layers());
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0100" && x.message.contains("delete-1")),
        "{d:?}"
    );
    // `mayCover` belongs to the layer: on a stack it is now (rightly) an unknown property
    let with_all = no_scrim.replace("layer: \"modal\",", "layer: \"modal\", mayCover: \"all\",");
    assert!(check_source("c.ts", &with_all, &rules_with_layers()).is_empty());
}

#[test]
fn explicit_layer_size_smaller_than_content_is_an_error() {
    // SUI-SPEC-M-LAYER-BOX
    let src = screen("login").replace(
        "place: \"bottom-end\",",
        "place: \"bottom-end\", width: 40, height: 20,",
    );
    let d = check_source("login.ts", &src, &rules_with_layers());
    assert!(d.iter().any(|x| x.code == "SUI0108"), "{d:?}");
}

#[test]
fn input_events_must_be_handled_and_inputs_have_fixed_boxes() {
    // SUI-SPEC-M-ROW-INPUT
    let src = screen("profile").replace(", edit: \"editing\"", "");
    let d = check_source("p.ts", &src, &rules_with_layers());
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0107" && x.message.contains("`name`")),
        "{d:?}"
    );
    let l = safeui_check::machine_layouts("p.ts", &screen("profile"), &rules_with_layers());
    let editing = l.iter().find(|s| s.state == "editing").unwrap();
    let name = editing.nodes.iter().find(|(id, _)| id == "name").unwrap().1;
    assert_eq!((name.w, name.h), (8.0 * 28.0 + 16.0, 40.0));
}

#[test]
fn rows_lay_children_out_horizontally() {
    // SUI-SPEC-M-ROW-INPUT
    let l = safeui_check::machine_layouts("c.ts", &screen("confirm"), &rules_with_layers());
    let list = l.iter().find(|s| s.state == "list").unwrap();
    let get = |id: &str| list.nodes.iter().find(|(i, _)| i == id).unwrap().1;
    let (name, del) = (get("name-1"), get("delete-1"));
    assert_eq!(name.y, del.y + 10.0);
    assert_eq!(del.x, name.x + name.w + 16.0);
    let row = get("row-1");
    assert_eq!(row.w, name.w + 16.0 + del.w);
}

#[test]
fn align_centers_row_children_and_cols_fixes_text_width() {
    // SUI-SPEC-M-ALIGN
    let l = safeui_check::machine_layouts("c.ts", &screen("confirm"), &rules_with_layers());
    let list = l.iter().find(|s| s.state == "list").unwrap();
    let get = |id: &str| list.nodes.iter().find(|(i, _)| i == id).unwrap().1;
    let (name, del, row) = (get("name-1"), get("delete-1"), get("row-1"));
    assert_eq!(name.w, 8.0 * 14.0);
    assert_eq!(row.h, 40.0);
    assert_eq!(name.y, row.y + 10.0, "20px text centred in a 40px row");
    assert_eq!(del.y, row.y);
    // Buttons now line up in a column because the names share one width.
    assert_eq!(get("delete-1").x, get("delete-2").x);
    assert_eq!(get("delete-2").x, get("delete-3").x);
}

#[test]
fn text_wider_than_cols_is_an_error() {
    // SUI-SPEC-M-ALIGN
    let src = screen("confirm").replace("cols: 14", "cols: 4");
    let d = check_source("c.ts", &src, &rules_with_layers());
    assert!(d.iter().any(|x| x.code == "SUI0109"), "{d:?}");
}

#[test]
fn stack_padding_grows_the_box_and_offsets_children() {
    // SUI-SPEC-M-PADDING
    let l = safeui_check::machine_layouts("l.ts", &screen("login"), &rules_with_layers());
    let idle = l.iter().find(|s| s.state == "idle").unwrap();
    let get = |id: &str| idle.nodes.iter().find(|(i, _)| i == id).unwrap().1;
    let (root, title) = (get("root"), get("title"));
    assert_eq!((title.x, title.y), (16.0, 16.0));
    let last = get("submit");
    assert_eq!(root.h, last.y + last.h + 16.0 - root.y);
    assert_eq!(root.w, get("email").w + 32.0);
}

#[test]
fn bound_inputs_must_name_declared_context_keys() {
    // SUI-SPEC-M-BIND
    let ok = screen("profile");
    assert!(check_source("p.ts", &ok, &rules_with_layers()).is_empty());
    let bad = ok.replace("bind: \"bio\"", "bind: \"biography\"");
    let d = check_source("p.ts", &bad, &rules_with_layers());
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0110" && x.message.contains("`biography`")),
        "{d:?}"
    );
    // Bound inputs with a value do not change layout: width stays 8*cols+16.
    let l = safeui_check::machine_layouts("p.ts", &ok, &rules_with_layers());
    let name = l[0].nodes.iter().find(|(i, _)| i == "name").unwrap().1;
    assert_eq!(name.w, 8.0 * 28.0 + 16.0);
}

#[test]
fn helper_functions_map_and_template_literals_are_evaluated() {
    // SUI-SPEC-M-HELPERS
    let rules = rules_with_layers();
    let src = screen("helpers");
    assert!(check_source("h.ts", &src, &rules).is_empty());
    let l = safeui_check::machine_layouts("h.ts", &src, &rules);
    let ids: Vec<&str> = l[0].nodes.iter().map(|(i, _)| i.as_str()).collect();
    for id in [
        "row-alpha",
        "row-gamma",
        "name-1",
        "name-3",
        "delete-beta",
        "heading",
    ] {
        assert!(ids.contains(&id), "{id} missing from {ids:?}");
    }
    // Same screen written as plain literals has the same geometry.
    let literal = r#"machine({ id: "l", initial: "list", states: { list: { view: stack({ id: "root", padding: space(4), gap: space(3), children: [
      text({ id: "heading", content: "Projects", variant: "heading" }),
      row({ id: "row-alpha", gap: space(4), align: "center", children: [text({ id: "name-1", content: "Project Alpha", cols: 14 }), button({ id: "delete-alpha", label: "Delete", onPress: "ask" })] }),
      row({ id: "row-beta", gap: space(4), align: "center", children: [text({ id: "name-2", content: "Project Beta", cols: 14 }), button({ id: "delete-beta", label: "Delete", onPress: "ask" })] }),
      row({ id: "row-gamma", gap: space(4), align: "center", children: [text({ id: "name-3", content: "Project Gamma", cols: 14 }), button({ id: "delete-gamma", label: "Delete", onPress: "ask" })] }),
    ] }), on: { ask: "list" } } } });"#;
    let a = safeui_check::machine_layouts("h.ts", &src, &rules);
    let b = safeui_check::machine_layouts("l.ts", literal, &rules);
    assert_eq!(a[0].nodes, b[0].nodes);
}

#[test]
fn helpers_support_const_locals_arithmetic_conditionals_and_named_map_callbacks() {
    // SUI-SPEC-M-HELPERS
    let rules = rules_with_layers();
    let src = r#"
      const gap2 = (n) => space(n + 1);
      function label(prefix, i) { const text_ = prefix + "-" + (i + 1); return text_; }
      const mk = (name, i) => text({ id: label("t", i), content: name });
      const names = ["a", "b"];
      const view = (wide) => stack({ id: "root", gap: gap2(wide ? 1 : 0), children: names.map(mk) });
      machine({ id: "m", initial: "a", states: { a: { view: view(true), on: {} } } });"#;
    assert!(check_source("m.ts", src, &rules).is_empty());
    let l = safeui_check::machine_layouts("m.ts", src, &rules);
    let get = |id: &str| l[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(get("t-2").y, 20.0 + 8.0, "gap2(1) = space(2) = 8px");
}

#[test]
fn helpers_are_plain_javascript_and_only_real_failures_are_reported() {
    // SUI-SPEC-M-HELPERS, SUI-SPEC-STAGE
    let rules = rules_with_layers();
    let wrap = |decls: &str, view: &str| {
        format!("{decls}\nmachine({{ id: \"m\", initial: \"a\", states: {{ a: {{ view: {view}, on: {{}} }} }} }});")
    };
    // valid JavaScript the old static evaluator refused: statements, operators, array methods
    let fine = [
        (
            "function f() { if (true) { return text({ id: \"t\", content: \"x\" }); } }",
            "f()",
        ),
        (
            "const f = (a) => a ** 2;",
            "text({ id: \"t\", content: \"x\", cols: f(3) })",
        ),
        (
            "const xs = [1, 2];",
            "stack({ id: \"r\", gap: space(1), children: xs.filter((x) => x > 1).map((x) => text({ id: \"t\" + x, content: \"x\" })) })",
        ),
    ];
    for (decls, view) in fine {
        let d = check_source("m.ts", &wrap(decls, view), &rules);
        assert!(
            d.iter().all(|x| x.code != "SUI0105" && x.code != "SUI0130"),
            "{decls} / {view}: {d:?}"
        );
    }
    // real failures: endless recursion, a free variable, a function used as a view, runaway work
    let bad = [
        ("const f = () => f();", "f()"),
        (
            "const f = (n) => [...f(n - 1), ...f(n - 1)];",
            "stack({ id: \"r\", gap: space(1), children: f(40) })",
        ),
        ("const f = () => outside;", "f()"),
    ];
    for (decls, view) in bad {
        let d = check_source("m.ts", &wrap(decls, view), &rules);
        assert!(
            d.iter().any(|x| x.code == "SUI0130"),
            "{decls} / {view}: {d:?}"
        );
    }
    let d = check_source("m.ts", &wrap("const f = () => 1;", "f"), &rules);
    assert!(d.iter().any(|x| x.code == "SUI0105"), "{d:?}");
}

#[test]
fn when_expands_each_combination_into_a_checked_variant() {
    // SUI-SPEC-M-WHEN
    let rules = rules_with_layers();
    let l = safeui_check::machine_layouts("s.ts", &screen("signup"), &rules);
    let names: Vec<_> = l.iter().map(|s| s.state.as_str()).collect();
    assert_eq!(names, vec!["form[email=empty]", "form[email=nonempty]"]);
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    assert!(has(&l[0], "required") && !has(&l[0], "next"));
    assert!(has(&l[1], "next") && !has(&l[1], "required"));
    assert_eq!(l[0].when.get("email"), Some(&false));
    assert!(check_source("s.ts", &screen("signup"), &rules).is_empty());
}

#[test]
fn conditional_overlap_is_found_only_in_the_variant_where_it_happens() {
    // SUI-SPEC-M-WHEN
    let rules = rules_with_layers();
    let src = r#"machine({ id: "m", initial: "a", context: { t: "" }, states: { a: {
      view: stack({ id: "root", gap: space(1), children: [
        button({ id: "go", label: "Go", onPress: "x", when: { key: "t", is: "nonempty" } }),
        layer({ id: "banner", layer: "toast", place: "top-start", width: 100, height: 30, when: { key: "t", is: "empty" }, children: [] }),
      ] }), on: { x: "a" } } } });"#;
    assert!(check_source("m.ts", src, &rules).is_empty());
    let both = src.replace(
        "when: { key: \"t\", is: \"empty\" }",
        "when: { key: \"t\", is: \"nonempty\" }",
    );
    let d = check_source("m.ts", &both, &rules);
    assert_eq!(codes(&d), vec!["SUI0100"], "{d:?}");
    assert!(
        d[0].message.contains("state `a[t=nonempty]`"),
        "{}",
        d[0].message
    );
}

#[test]
fn when_keys_must_be_declared_and_limited() {
    // SUI-SPEC-M-WHEN
    let rules = rules_with_layers();
    let bad = screen("signup").replace(
        "key: \"email\", is: \"empty\"",
        "key: \"emial\", is: \"empty\"",
    );
    assert!(check_source("s.ts", &bad, &rules)
        .iter()
        .any(|x| x.code == "SUI0110" && x.message.contains("`emial`")));
    let many = (0..13)
        .map(|i| format!("text({{ id: \"t{i}\", content: \"x\", when: {{ key: \"k{i}\", is: \"empty\" }} }})"))
        .collect::<Vec<_>>()
        .join(", ");
    let ctx = (0..13)
        .map(|i| format!("k{i}: \"\""))
        .collect::<Vec<_>>()
        .join(", ");
    let src = format!("machine({{ id: \"m\", initial: \"a\", context: {{ {ctx} }}, states: {{ a: {{ view: stack({{ id: \"r\", gap: space(1), children: [{many}] }}), on: {{}} }} }} }});");
    assert!(check_source("m.ts", &src, &rules)
        .iter()
        .any(|x| x.code == "SUI0116"));
}

#[test]
fn variants_have_fixed_metrics_and_unknown_ones_are_errors() {
    // SUI-SPEC-M-TYPO
    let rules = rules_with_layers();
    let l = safeui_check::machine_layouts("a.ts", &screen("article"), &rules);
    let get = |id: &str| l[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!((get("headline").w, get("headline").h), (11.0 * 13.0, 28.0));
    assert_eq!((get("byline").w, get("byline").h), (7.0 * 21.0, 16.0));
    let bad = screen("article").replace("variant: \"caption\"", "variant: \"huge\"");
    let d = check_source("a.ts", &bad, &rules);
    assert!(d.iter().any(|x| x.code == "SUI0114"), "{d:?}");
}

#[test]
fn wrapping_is_greedy_and_validated() {
    // SUI-SPEC-M-WRAP
    use safeui_check::machine_check::wrap_lines;
    assert_eq!(wrap_lines("aa bb cc", 5.0), Ok(2));
    assert_eq!(wrap_lines("aa bb cc", 8.0), Ok(1));
    assert_eq!(wrap_lines("", 8.0), Ok(1));
    assert!(wrap_lines("abcdefghij", 5.0).is_err());
    let rules = rules_with_layers();
    let l = safeui_check::machine_layouts("a.ts", &screen("article"), &rules);
    let summary = l[0].nodes.iter().find(|(i, _)| i == "summary").unwrap().1;
    assert_eq!((summary.w, summary.h), (8.0 * 28.0, 4.0 * 20.0));
    let no_cols = screen("article").replace("cols: 28,", "");
    assert!(check_source("a.ts", &no_cols, &rules)
        .iter()
        .any(|x| x.code == "SUI0115"));
    let wide = screen("article")
        .replace("Release notes", "x")
        .replace("This release adds", "注文確認 adds");
    assert!(
        check_source("a.ts", &wide, &rules)
            .iter()
            .all(|x| x.code != "SUI0115"),
        "wide characters now wrap between characters"
    );
}

fn tiny(view: &str) -> String {
    format!(
        "machine({{ id: \"m\", initial: \"a\", states: {{ a: {{ view: {view}, on: {{}} }} }} }});"
    )
}

#[test]
fn low_contrast_text_is_an_error_with_candidates() {
    // SUI-SPEC-CONTRAST
    let src = tiny(
        "stack({ id: \"root\", gap: space(1), background: color(\"surface\"), children: [text({ id: \"t\", content: \"Hi\", color: color(\"white\") })] })",
    );
    let d = check_source("c.ts", &src, &rules_with_layers());
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code, "SUI0111");
    assert_eq!(d[0].expected.as_deref(), Some(">= 4.5:1"));
    assert!(
        d[0].found
            .as_deref()
            .unwrap()
            .contains("#ffffff on #f1f3f4"),
        "{:?}",
        d[0].found
    );
    let help = d[0].help.as_deref().unwrap();
    assert!(
        help.contains("text (") && help.contains("primary ("),
        "{help}"
    );
    // The same text on the default page background (white) is the same colour on itself: also fails.
    let on_page = tiny("text({ id: \"t\", content: \"Hi\", color: color(\"white\") })");
    assert_eq!(
        check_source("c.ts", &on_page, &rules_with_layers())[0].code,
        "SUI0111"
    );
    // Good pairs pass.
    let ok = tiny("text({ id: \"t\", content: \"Hi\", color: color(\"text\") })");
    assert!(check_source("c.ts", &ok, &rules_with_layers()).is_empty());
}

#[test]
fn buttons_use_their_own_background_and_layers_their_own_fill() {
    // SUI-SPEC-CONTRAST
    let white_on_default =
        tiny("button({ id: \"b\", label: \"Go\", onPress: \"x\", color: color(\"white\") })")
            .replace("on: {}", "on: { x: \"a\" }");
    let d = check_source("c.ts", &white_on_default, &rules_with_layers());
    assert_eq!(
        d[0].code, "SUI0111",
        "white on the default grey button fails: {d:?}"
    );
    let toast = tiny(
        "stack({ id: \"root\", gap: space(1), children: [layer({ id: \"l\", layer: \"toast\", place: \"bottom-end\", background: color(\"danger\"), children: [text({ id: \"t\", content: \"x\", color: color(\"white\") })] })] })",
    );
    assert!(check_source("c.ts", &toast, &rules_with_layers()).is_empty());
}

#[test]
fn unresolvable_colours_need_review_and_empty_colors_skips_the_check() {
    // SUI-SPEC-CONTRAST
    let rules = safeui_rules::parse(
        "version: 1\npalette: [a, b]\ncolors: {a: '#000000'}\nspace_steps: [1]\nforbidden_apis: []\nforbidden_props: []\n",
    )
    .unwrap();
    let src = tiny("text({ id: \"t\", content: \"Hi\", color: color(\"b\") })");
    let d = check_source("c.ts", &src, &rules);
    assert_eq!(codes(&d), vec!["SUI0112"]);
    assert_eq!(d[0].severity, Severity::NeedsReview);
    let none = safeui_rules::parse(
        "version: 1\npalette: [a]\nspace_steps: [1]\nforbidden_apis: []\nforbidden_props: []\n",
    )
    .unwrap();
    assert!(check_source(
        "c.ts",
        &tiny("text({ id: \"t\", content: \"Hi\", color: color(\"a\") })"),
        &none
    )
    .is_empty());
}

#[test]
fn min_contrast_is_configurable() {
    // SUI-SPEC-CONTRAST
    let src = tiny("text({ id: \"t\", content: \"Hi\", color: color(\"primary\") })");
    assert!(check_source("c.ts", &src, &rules_with_layers()).is_empty());
    let strict =
        safeui_rules::parse(&format!("{}min_contrast: 7\n", read("examples/rules.yaml"))).unwrap();
    assert_eq!(check_source("c.ts", &src, &strict)[0].code, "SUI0111");
}

#[test]
fn radius_steps_are_validated_and_cards_render_without_layout_change() {
    // SUI-SPEC-CHECK-RADIUS, SUI-SPEC-UI-BORDER
    let rules = rules_with_layers();
    assert!(check_source("a.ts", "radius(2);", &rules).is_empty());
    let d = check_source("a.ts", "radius(9);", &rules);
    assert_eq!(codes(&d), vec!["SUI0113"]);
    assert_eq!(d[0].expected.as_deref(), Some("one of: 0, 1, 2, 3, 4"));
    assert!(check_source("card.ts", &screen("card"), &rules).is_empty());
    // border/radius are evaluated as constructors and do not change geometry (padding 16 each side).
    let l = safeui_check::machine_layouts("card.ts", &screen("card"), &rules);
    let panel = l[0].nodes.iter().find(|(i, _)| i == "panel").unwrap().1;
    let title = l[0].nodes.iter().find(|(i, _)| i == "title").unwrap().1;
    assert_eq!((title.x - panel.x, title.y - panel.y), (16.0, 16.0));
}

#[test]
fn layer_covering_layer_is_reported_unless_intended() {
    // SUI-SPEC-M-LAYER-OVERLAP
    let bad = read("examples/dynamic-layers/toasts.ts");
    let d = run(&bad);
    let hit: Vec<_> = d.iter().filter(|x| x.code == "SUI0117").collect();
    assert_eq!(hit.len(), 1, "{d:?}");
    assert!(hit[0].message.contains("`toast-b` covers layer `toast-a`"));
    assert_eq!(hit[0].repro_path, vec!["initial: idle", "sync -> both"]);
    // different places: clean
    let moved = bad.replace(
        "id: \"toast-b\", layer: \"toast\", place: \"bottom-end\"",
        "id: \"toast-b\", layer: \"toast\", place: \"top-end\"",
    );
    assert!(run(&moved).iter().all(|x| x.code != "SUI0117"));
    // on purpose: mayCover on the upper layer, or scrim
    let may = bad.replace(
        "id: \"toast-b\", layer: \"toast\",",
        "id: \"toast-b\", layer: \"toast\", mayCover: [\"toast-a\"],",
    );
    assert!(run(&may).iter().all(|x| x.code != "SUI0117"));
    let scrim = bad.replace(
        "id: \"toast-b\", layer: \"toast\",",
        "id: \"toast-b\", layer: \"toast\", scrim: true,",
    );
    assert!(run(&scrim).iter().all(|x| x.code != "SUI0117"));
}

#[test]
fn base_content_wider_than_viewport_is_reported() {
    // SUI-SPEC-M-OVERFLOW
    let bad = read("examples/dynamic-layers/wide-table.ts");
    let d = run(&bad);
    let hit: Vec<_> = d.iter().filter(|x| x.code == "SUI0118").collect();
    assert_eq!(hit.len(), 1, "{d:?}");
    assert!(hit[0]
        .message
        .contains("overflows the 360px viewport by 32px"));
    assert!(hit[0].message.contains("edit0"));
    let fixed = bad
        .replace("cell(`ro${i}`, d.role, 8), ", "")
        .replace("cell(\"hr\", \"Role\", 8), ", "");
    assert!(
        run(&fixed).iter().all(|x| x.code != "SUI0118"),
        "{:?}",
        run(&fixed)
    );
}

#[test]
fn wide_character_text_wraps_between_characters() {
    // SUI-SPEC-M-WRAP
    use safeui_check::machine_check::wrap_lines;
    // 28 cols = 14 wide chars per line
    assert_eq!(wrap_lines("あいうえおかきくけこさしすせ", 28.0), Ok(1));
    assert_eq!(wrap_lines("あいうえおかきくけこさしすせそ", 28.0), Ok(2));
    assert_eq!(wrap_lines("ab あいう", 6.0), Ok(2));
    assert!(wrap_lines("あ", 1.0).is_err());
    assert_eq!(
        wrap_lines("hello world", 8.0),
        Ok(2),
        "Latin keeps word wrap"
    );
    assert!(run(&read("examples/screens/japanese.ts"))
        .iter()
        .all(|x| x.code != "SUI0115"));
}

#[test]
fn fill_and_justify_lay_out_against_the_viewport() {
    // SUI-SPEC-M-FILL
    let rules = rules_with_layers();
    let src = read("examples/screens/shell.ts");
    let l = safeui_check::machine_layouts("s.ts", &src, &rules);
    let r = |id: &str| l[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(r("root").w, 360.0);
    assert_eq!(r("header").w, 360.0);
    // `between`: the account button ends at the right edge minus the header padding (12)
    assert_eq!(r("account").x + r("account").w, 360.0 - 12.0);
    // equal columns
    assert_eq!(r("s1").w, r("s2").w);
    // a fill child of a plain row is reported
    let bad = src.replace("id: \"cards\", fill: true,", "id: \"cards\",");
    assert!(check_source("s.ts", &bad, &rules)
        .iter()
        .any(|d| d.code == "SUI0119"));
    assert!(check_source("s.ts", &src, &rules).is_empty());
}

#[test]
fn anchored_layer_hangs_off_its_anchor() {
    // SUI-SPEC-M-ANCHOR
    let rules = rules_with_layers();
    let src = read("examples/screens/dropdown.ts");
    let l = safeui_check::machine_layouts("d.ts", &src, &rules);
    let open = l.iter().find(|s| s.state == "open").unwrap();
    let r = |id: &str| open.nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(r("menu").x, r("more").x);
    assert_eq!(r("menu").y, r("more").y + r("more").h + 4.0);
    assert!(check_source("d.ts", &src, &rules).is_empty());
    let missing = src.replace("anchor: \"more\"", "anchor: \"nope\"");
    assert!(check_source("d.ts", &missing, &rules)
        .iter()
        .any(|d| d.code == "SUI0120"));
    let covering = src.replace("mayCover: [\"body\", \"delete\"], ", "");
    assert!(check_source("d.ts", &covering, &rules)
        .iter()
        .any(|d| d.code == "SUI0100"));
}

#[test]
fn value_conditions_expand_into_realisable_variants_with_witness_contexts() {
    // SUI-SPEC-M-WHEN-VALUES
    let rules = rules_with_layers();
    let src = read("examples/screens/password.ts");
    let l = safeui_check::machine_layouts("p.ts", &src, &rules);
    assert_eq!(l.len(), 4);
    let v = |label: &str| l.iter().find(|s| s.state.ends_with(label)).unwrap();
    let ok = v("[pw2!=pw=no,pw<8=no]");
    assert_eq!(ok.context["pw"], ok.context["pw2"]);
    assert!(ok.context["pw"].chars().count() >= 8);
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    assert!(!has(ok, "short") && !has(ok, "mismatch"));
    assert!(
        has(v("[pw2!=pw=yes,pw<8=yes]"), "short") && has(v("[pw2!=pw=yes,pw<8=yes]"), "mismatch")
    );
    assert!(check_source("p.ts", &src, &rules).is_empty());
    let undeclared = src.replace("from: \"pw\"", "from: \"nope\"");
    assert!(check_source("p.ts", &undeclared, &rules)
        .iter()
        .any(|d| d.code == "SUI0110"));
    // impossible combination is dropped: "same" and "differs" on the same pair
    let both = src.replace("is: \"shorterThan\", n: 8", "is: \"same\", from: \"pw2\"");
    let l2 = safeui_check::machine_layouts("p.ts", &both, &rules);
    assert_eq!(
        l2.len(),
        2,
        "{:?}",
        l2.iter().map(|s| &s.state).collect::<Vec<_>>()
    );
}

#[test]
fn toggle_has_fixed_geometry_and_is_checked_like_input_and_button() {
    // SUI-SPEC-M-TOGGLE
    let rules = rules_with_layers();
    let src = read("examples/screens/settings-toggles.ts");
    let l = safeui_check::machine_layouts("t.ts", &src, &rules);
    let r = |id: &str| {
        l.iter()
            .flat_map(|s| s.nodes.iter())
            .find(|(i, _)| i == id)
            .unwrap()
            .1
    };
    assert_eq!((r("email").w, r("email").h), (20.0 + 8.0 + 8.0 * 8.0, 40.0));
    assert!(check_source("t.ts", &src, &rules).is_empty());
    let undeclared = src.replace("bind: \"push\"", "bind: \"nope\"");
    assert!(check_source("t.ts", &undeclared, &rules)
        .iter()
        .any(|d| d.code == "SUI0110"));
    let dead = src.replace(
        "on: { flip: \"main\", save: \"main\" }",
        "on: { save: \"main\" }",
    );
    assert!(check_source("t.ts", &dead, &rules)
        .iter()
        .any(|d| d.code == "SUI0107"));
}

#[test]
fn select_has_fixed_geometry_and_is_validated() {
    // SUI-SPEC-M-SELECT
    let rules = rules_with_layers();
    let src = read("examples/screens/plan-select.ts");
    let l = safeui_check::machine_layouts("s.ts", &src, &rules);
    let plan = l[0].nodes.iter().find(|(i, _)| i == "plan").unwrap().1;
    // Free(4)+Pro(3)+Team(4) cells = 11 * 8 + 3 * 32
    assert_eq!((plan.w, plan.h), (11.0 * 8.0 + 96.0, 40.0));
    assert!(check_source("s.ts", &src, &rules).is_empty());
    let bad_initial = src.replace("plan: \"Free\"", "plan: \"Gold\"");
    assert!(check_source("s.ts", &bad_initial, &rules)
        .iter()
        .any(|d| d.code == "SUI0121"));
    let dup = src.replace("[\"Free\", \"Pro\", \"Team\"]", "[\"Free\", \"Free\"]");
    assert!(check_source("s.ts", &dup, &rules)
        .iter()
        .any(|d| d.code == "SUI0121"));
    let dead = src.replace(
        "on: { pick: \"main\", go: \"main\" }",
        "on: { go: \"main\" }",
    );
    assert!(check_source("s.ts", &dead, &rules)
        .iter()
        .any(|d| d.code == "SUI0107"));
    let undeclared = src.replace("bind: \"plan\"", "bind: \"nope\"");
    assert!(check_source("s.ts", &undeclared, &rules)
        .iter()
        .any(|d| d.code == "SUI0110"));
}

#[test]
fn progress_has_fixed_geometry_and_is_validated() {
    // SUI-SPEC-M-PROGRESS
    let rules = rules_with_layers();
    let src = read("examples/screens/upload-progress.ts");
    let l = safeui_check::machine_layouts("p.ts", &src, &rules);
    assert_eq!(l.len(), 3);
    let bar = l[0].nodes.iter().find(|(i, _)| i == "bar").unwrap().1;
    assert_eq!((bar.w, bar.h), (240.0, 12.0));
    assert!(check_source("p.ts", &src, &rules).is_empty());
    let over = src.replace("bar(10)", "bar(11)");
    assert!(check_source("p.ts", &over, &rules)
        .iter()
        .any(|d| d.code == "SUI0122"));
    let zero = src.replace("max: 10", "max: 0");
    assert!(check_source("p.ts", &zero, &rules)
        .iter()
        .any(|d| d.code == "SUI0122"));
}

#[test]
fn int_context_set_transitions_and_bound_progress_are_validated() {
    // SUI-SPEC-M-INT-CONTEXT
    let rules = rules_with_layers();
    let src = read("examples/screens/stepper.ts");
    assert!(check_source("s.ts", &src, &rules).is_empty());
    let l = safeui_check::machine_layouts("s.ts", &src, &rules);
    let bar = l[0].nodes.iter().find(|(i, _)| i == "bar").unwrap().1;
    assert_eq!((bar.w, bar.h), (200.0, 12.0));
    let has = |s: &str, code: &str| {
        check_source("s.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    assert!(has(&src.replace("value: 2", "value: 9"), "SUI0123"));
    assert!(has(
        &src.replace("set: { step: \"+1\" }", "set: { nope: \"+1\" }"),
        "SUI0123"
    ));
    assert!(has(
        &src.replace("set: { step: \"+1\" }", "set: { step: \"*2\" }"),
        "SUI0123"
    ));
    assert!(has(&src.replace("max: 5, cols", "max: 4, cols"), "SUI0122"));
    assert!(has(
        &src.replace("bind: \"step\", max", "bind: \"nope\", max"),
        "SUI0122"
    ));
    // the string-target shorthand still works next to the object form
    let mixed = src.replace(
        "reset: { to: \"main\", set: { step: 0 } }",
        "reset: \"main\"",
    );
    assert!(check_source("s.ts", &mixed, &rules).is_empty());
}

#[test]
fn int_dependent_text_is_checked_for_every_value() {
    // SUI-SPEC-M-INT-TEXT
    let rules = rules_with_layers();
    let src = read("examples/screens/cart.ts");
    assert!(check_source("c.ts", &src, &rules).is_empty());
    let l = safeui_check::machine_layouts("c.ts", &src, &rules);
    let total = l[0].nodes.iter().find(|(i, _)| i == "total").unwrap().1;
    assert_eq!((total.w, total.h), (11.0 * 11.0, 28.0));
    let has = |s: &str, code: &str| {
        check_source("c.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // "Total: $108" is 11 cells; 10 is too narrow only for the widest value (qty 9)
    assert!(has(&src.replace("cols: 11,", "cols: 10,"), "SUI0109"));
    assert!(has(&src.replace("cols: 11, variant", "variant"), "SUI0124"));
    assert!(has(
        &src.replace("val({ key: \"qty\", times: 12 })", "val({ key: \"nope\" })"),
        "SUI0124"
    ));
    assert!(has(&src.replace("times: 12", "times: 1.5"), "SUI0124"));
    // ten digits of range would not fit 3 columns either: widening the range is caught
    assert!(has(&src.replace("max: 9", "max: 99"), "SUI0109"));
}

#[test]
fn numeric_when_expands_into_variants_with_int_witnesses() {
    // SUI-SPEC-M-INT-WHEN
    let rules = rules_with_layers();
    let src = read("examples/screens/cart.ts");
    assert!(check_source("c.ts", &src, &rules).is_empty());
    let l = safeui_check::machine_layouts("c.ts", &src, &rules);
    assert_eq!(l.len(), 2);
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    let full = l
        .iter()
        .find(|s| s.state.ends_with("[qty>=1=yes]"))
        .unwrap();
    let empty = l.iter().find(|s| s.state.ends_with("[qty>=1=no]")).unwrap();
    assert!(has(full, "pay") && !has(full, "empty"));
    assert!(has(empty, "empty") && !has(empty, "pay"));
    assert_eq!(full.context["qty"], "1", "the initial value is preferred");
    assert_eq!(empty.context["qty"], "0");
    let undeclared = src.replace(
        "key: \"qty\", is: \"atLeast\"",
        "key: \"nope\", is: \"atLeast\"",
    );
    assert!(check_source("c.ts", &undeclared, &rules)
        .iter()
        .any(|d| d.code == "SUI0110"));
}

#[test]
fn equals_conditions_switch_content_by_select_value() {
    // SUI-SPEC-M-WHEN-EQUALS
    let rules = rules_with_layers();
    let src = read("examples/screens/tabs.ts");
    assert!(check_source("t.ts", &src, &rules).is_empty());
    let l = safeui_check::machine_layouts("t.ts", &src, &rules);
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    let on = |value: &str| {
        l.iter()
            .find(|s| s.context.get("tab").is_some_and(|t| t == value))
            .unwrap_or_else(|| panic!("no variant for {value}"))
    };
    assert!(has(on("Activity"), "a") && !has(on("Activity"), "o") && has(on("Activity"), "free"));
    assert!(has(on("Billing"), "pay") && !has(on("Billing"), "free"));
    let undeclared = src.replace(
        "key: \"tab\", is: \"equals\", value: \"Overview\"",
        "key: \"nope\", is: \"equals\", value: \"Overview\"",
    );
    assert!(check_source("t.ts", &undeclared, &rules)
        .iter()
        .any(|d| d.code == "SUI0110"));
}

#[test]
fn natural_javascript_is_evaluated_statically() {
    // SUI-SPEC-M-EVAL-JS
    let rules = rules_with_layers();
    let src = read("examples/screens/calendar-week.ts");
    assert!(check_source("c.ts", &src, &rules).is_empty());
    let l = safeui_check::machine_layouts("c.ts", &src, &rules);
    assert_eq!(l.len(), 2);
    let none = l.iter().find(|s| s.state == "none").unwrap();
    // Array.from builds 5 heads, .map with a closure builds 5 day buttons, filter/join builds the title
    assert_eq!(
        none.nodes
            .iter()
            .filter(|(i, _)| i.starts_with("h") && i.len() == 2 && i != "heads")
            .count(),
        5
    );
    assert_eq!(
        none.nodes
            .iter()
            .filter(|(i, _)| i.starts_with("d"))
            .count(),
        5
    );
    let title = none.nodes.iter().find(|(i, _)| i == "title").unwrap().1;
    assert_eq!(
        title.w,
        11.0 * "Mon / Wed".len() as f64,
        "filter+join gave `Mon / Wed`"
    );
    // every JavaScript operator works now that the file is executed
    let other = src.replace("sel === n", "sel ** n");
    let d = check_source("c.ts", &other, &rules);
    assert!(
        d.iter().all(|x| x.code != "SUI0105" && x.code != "SUI0130"),
        "{d:?}"
    );
}

#[test]
fn button_arg_shares_one_event_and_unhandled_events_are_grouped() {
    // SUI-SPEC-M-EVENT-ARG
    let rules = rules_with_layers();
    let src = read("examples/screens/keypad.ts");
    assert!(check_source("k.ts", &src, &rules).is_empty());
    let has = |s: &str, code: &str| {
        check_source("k.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // an arg outside the int's range, and a missing arg
    assert!(has(&src.replace("max: 9", "max: 8"), "SUI0123"));
    assert!(has(&src.replace(", arg: d }", " }"), "SUI0123"));
    // ten buttons, one unhandled event: a single grouped SUI0107
    let dead = src.replace(
        "on: { press: { to: \"main\", set: { last: \"$arg\" } } }",
        "on: {}",
    );
    let d = check_source("k.ts", &dead, &rules);
    let hits: Vec<_> = d.iter().filter(|x| x.code == "SUI0107").collect();
    assert_eq!(hits.len(), 1, "{d:?}");
    assert!(hits[0].message.contains("10 controls") && hits[0].message.contains("`k1`"));
}

#[test]
fn choice_context_is_validated_shown_and_set() {
    // SUI-SPEC-M-CHOICE
    let rules = rules_with_layers();
    let src = read("examples/screens/day-picker.ts");
    assert!(
        check_source("d.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("d.ts", &src, &rules)
    );
    let has_code = |s: &str, code: &str| {
        check_source("d.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // an arg that is not an option, a literal that is not an option, an initial value outside the options
    assert!(has_code(&src.replace("arg: d", "arg: \"Sun\""), "SUI0123"));
    assert!(has_code(
        &src.replace("set: { day: \"Mon\" }", "set: { day: \"Sun\" }"),
        "SUI0123"
    ));
    assert!(has_code(
        &src.replace("value: \"Mon\", options", "value: \"Sun\", options"),
        "SUI0123"
    ));
    // a select may not offer something the choice does not have
    assert!(has_code(
        &src.replace("options: [\"Mon\", \"Fri\"]", "options: [\"Mon\", \"Sun\"]"),
        "SUI0121"
    ));
    // the shown text is checked against every option: "Selected: Wed" is 13 cells, so 12 is too narrow
    assert!(has_code(&src.replace("cols: 13", "cols: 12"), "SUI0109"));
}

#[test]
fn val_sums_and_counts_are_checked_for_every_combination() {
    // SUI-SPEC-M-VAL-SUM
    let rules = rules_with_layers();
    let src = read("examples/screens/cart-total.ts");
    assert!(
        check_source("c.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("c.ts", &src, &rules)
    );
    let l = safeui_check::machine_layouts("c.ts", &src, &rules);
    let r = |id: &str| l[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(r("total").w, 11.0 * 10.0, "fixed cols box");
    let has = |s: &str, code: &str| {
        check_source("c.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // the widest total is 5*12+5*8 = 100 -> "Total $100" is 10 cells: 9 columns is too narrow
    assert!(has(
        &src.replace(
            "variant: \"heading\", cols: 10",
            "variant: \"heading\", cols: 9"
        ),
        "SUI0109"
    ));
    assert!(has(
        &src.replace("key: \"tea\", times: 8", "key: \"nope\", times: 8"),
        "SUI0124"
    ));
    assert!(has(
        &src.replace("count: [\"a\", \"b\", \"c\"]", "count: [\"a\", \"beans\"]"),
        "SUI0124"
    ));
    // "3 tasks left" is 12 cells
    assert!(has(&src.replace("cols: 12 })", "cols: 11 })"), "SUI0109"));
}

#[test]
fn many_when_conditions_are_checked_by_sampling_and_reported_for_review() {
    // SUI-SPEC-M-WHEN-SAMPLED
    let rules = rules_with_layers();
    let src = read("examples/screens/board.ts");
    let d = check_source("b.ts", &src, &rules);
    let review: Vec<_> = d.iter().filter(|x| x.code == "SUI0116").collect();
    assert_eq!(review.len(), 1, "{d:?}");
    assert_eq!(review[0].severity, Severity::NeedsReview);
    assert!(
        review[0].message.contains("28 sampled variants"),
        "{}",
        review[0].message
    );
    assert!(
        d.iter().all(|x| x.code == "SUI0116"),
        "no other diagnostics: {d:?}"
    );
    let l = safeui_check::machine_layouts("b.ts", &src, &rules);
    assert_eq!(l.len(), 28);
    // a layout problem is still found in the sampled variants: a cell mark wider than its button
    let wide = src.replace("label: \"X\"", "label: \"XXXXXXXXXXXXXXXXXXXX\"");
    assert!(check_source("b.ts", &wide, &rules)
        .iter()
        .any(|x| x.code == "SUI0118"));
}

#[test]
fn compact_buttons_fit_a_seven_column_calendar() {
    // SUI-SPEC-M-COMPACT
    let rules = rules_with_layers();
    let src = read("examples/screens/calendar.ts");
    assert!(
        check_source("c.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("c.ts", &src, &rules)
    );
    let l = safeui_check::machine_layouts("c.ts", &src, &rules);
    let r = |id: &str| l[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    // "1" is one cell: 8 + 16 wide, 32 high; "21" is two cells: 32 wide
    assert_eq!((r("d1").w, r("d1").h), (24.0, 32.0));
    assert_eq!(r("d21").w, 32.0);
    // seven equal columns: (360 - 2*12) / 7 = 48 each, the last column ends inside the viewport
    assert_eq!(r("c1").w, 48.0);
    assert!(r("c7").x + r("c7").w <= 360.0);
    // with regular buttons a two-digit day fills its whole 48px column (cells touch); compact leaves air
    let regular = src.replace(", size: \"compact\"", "");
    let lr = safeui_check::machine_layouts("c.ts", &regular, &rules);
    let rr = |id: &str| lr[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(rr("d21").w, rr("c21").w);
    assert!(r("d21").w < r("c21").w);
}

#[test]
fn fill_height_pins_the_last_child_to_the_bottom() {
    // SUI-SPEC-M-FILL-HEIGHT
    let rules = rules_with_layers();
    let src = read("examples/screens/chat-pinned.ts");
    assert!(
        check_source("c.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("c.ts", &src, &rules)
    );
    let l = safeui_check::machine_layouts("c.ts", &src, &rules);
    let on = l
        .iter()
        .find(|s| s.context.get("draft").is_some_and(|d| !d.is_empty()))
        .unwrap();
    let r = |id: &str| on.nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(r("root").h, 640.0);
    assert_eq!(r("top").y, 12.0, "the top group stays at the top");
    // the composer's bottom edge sits at viewport height minus the root padding (12)
    assert_eq!(r("composer").y + r("composer").h, 640.0 - 12.0);
    let has = |s: &str, code: &str| {
        check_source("c.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    assert!(has(
        &src.replace(
            "id: \"top\", fill: true,",
            "id: \"top\", fill: true, fillHeight: true,"
        ),
        "SUI0125"
    ));
    // content taller than the viewport cannot fill it: 40 bubbles do not fit in 640px
    let rows = (0..40)
        .map(|i| format!("text({{ id: \"x{i}\", content: \"line\" }})"))
        .collect::<Vec<_>>()
        .join(", ");
    let tall = src.replace(
        "text({ id: \"title\", content: \"Aiko\", variant: \"heading\" }),",
        &format!("{rows},"),
    );
    assert!(has(&tall, "SUI0125"));
}

#[test]
fn when_logic_and_int_comparison_drive_the_variants() {
    // SUI-SPEC-M-WHEN-LOGIC
    let rules = rules_with_layers();
    let src = read("examples/screens/transfer-numeric.ts");
    assert!(
        check_source("t.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("t.ts", &src, &rules)
    );
    let l = safeui_check::machine_layouts("t.ts", &src, &rules);
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    let ctx = |s: &safeui_check::machine_check::StateLayout, k: &str| -> i64 {
        s.context[k].parse().unwrap()
    };
    // the amount is above the balance: the error shows and Send is hidden
    let over = l
        .iter()
        .find(|s| ctx(s, "amount") > ctx(s, "balance"))
        .expect("an over-balance variant");
    assert!(has(over, "over") && !has(over, "send"));
    // a valid amount with a recipient: Send shows, no error
    let ok = l
        .iter()
        .find(|s| {
            ctx(s, "amount") >= 1
                && ctx(s, "amount") <= ctx(s, "balance")
                && !s.context["to"].is_empty()
        })
        .expect("a valid variant");
    assert!(has(ok, "send") && !has(ok, "over") && !has(ok, "zero"));
    // a zero amount hides Send and shows the hint
    let zero = l.iter().find(|s| ctx(s, "amount") == 0).unwrap();
    assert!(has(zero, "zero") && !has(zero, "send"));
    // undeclared compared key
    let bad = src.replace(
        "than: \"balance\" } }),\n        text({ id: \"zero\"",
        "than: \"nope\" } }),\n        text({ id: \"zero\"",
    );
    assert!(check_source("t.ts", &bad, &rules)
        .iter()
        .any(|d| d.code == "SUI0110"));
    // an input bound to a key that is neither string nor int is still an error
    let undeclared = src.replace("bind: \"amount\"", "bind: \"nope\"");
    assert!(check_source("t.ts", &undeclared, &rules)
        .iter()
        .any(|d| d.code == "SUI0110"));
}

#[test]
fn wide_range_int_text_is_checked_at_digit_boundaries() {
    // SUI-SPEC-M-INT-TEXT-WIDE
    let rules = rules_with_layers();
    let src = read("examples/screens/transfer-numeric.ts");
    // "Balance $9999" is 13 cells: 14 fits, 12 does not, although 0..9999 has 10000 values
    assert!(check_source("t.ts", &src, &rules).is_empty());
    let narrow = src.replace("cols: 14 })", "cols: 12 })");
    assert!(check_source("t.ts", &narrow, &rules)
        .iter()
        .any(|d| d.code == "SUI0109"));
}

#[test]
fn after_can_set_ints_and_is_validated_like_a_transition() {
    // SUI-SPEC-M-AFTER-SET
    let rules = rules_with_layers();
    let src = read("examples/screens/countdown.ts");
    assert!(
        check_source("c.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("c.ts", &src, &rules)
    );
    let has = |s: &str, code: &str| {
        check_source("c.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    assert!(has(
        &src.replace("set: { secs: \"-1\" }", "set: { nope: \"-1\" }"),
        "SUI0123"
    ));
    assert!(has(
        &src.replace("set: { secs: \"-1\" }", "set: { secs: \"*2\" }"),
        "SUI0123"
    ));
}

#[test]
fn guarded_transitions_are_validated_and_count_for_reachability() {
    // SUI-SPEC-M-GUARDS
    let rules = rules_with_layers();
    let src = read("examples/screens/quiz-guarded.ts");
    assert!(
        check_source("q.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("q.ts", &src, &rules)
    );
    let has = |s: &str, code: &str| {
        check_source("q.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // no unconditional last branch
    assert!(has(
        &src.replace(
            "          { to: \"wrong\" },\n        ],\n      },\n      after",
            "        ],\n      },\n      after"
        ),
        "SUI0126"
    ));
    // a branch target that is not a state, a set on a non-int, an undeclared guard key
    assert!(has(
        &src.replace("to: \"right\", set", "to: \"nowhere\", set"),
        "SUI0102"
    ));
    assert!(has(
        &src.replace("set: { score: \"+1\" }", "set: { nope: \"+1\" }"),
        "SUI0123"
    ));
    assert!(has(
        &src.replace(
            "key: \"picked\", is: \"equals\"",
            "key: \"nope\", is: \"equals\""
        ),
        "SUI0110"
    ));
    // `right` is only reachable through the guarded branch: removing the state's other way in keeps it reachable,
    // but pointing the branch elsewhere makes it unreachable
    assert!(has(
        &src.replace("to: \"right\", set", "to: \"wrong\", set"),
        "SUI0101"
    ));
}

#[test]
fn state_invariants_restrict_variants_and_are_enforced_on_transitions() {
    // SUI-SPEC-M-STATE-INVARIANTS
    let rules = rules_with_layers();
    let src = read("examples/screens/delivery-tracking.ts");
    assert!(
        check_source("d.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("d.ts", &src, &rules)
    );
    let l = safeui_check::machine_layouts("d.ts", &src, &rules);
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    let arrived = l.iter().find(|s| s.state.starts_with("arrived")).unwrap();
    assert!(
        !has(arrived, "cancel"),
        "stage is 4 in `arrived`: no cancel button"
    );
    assert_eq!(arrived.context["stage"], "4");
    let cooking = l.iter().find(|s| s.state.starts_with("cooking")).unwrap();
    assert!(has(cooking, "cancel"));
    let has_code = |s: &str, code: &str| {
        check_source("d.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // a transition that does not set the stage breaks the target's invariant
    assert!(has_code(
        &src.replace("{ to: \"arrived\", set: { stage: 4 } }", "\"arrived\""),
        "SUI0127"
    ));
    // add: +1 from the wrong source range also breaks it
    assert!(has_code(
        &src.replace(
            "{ to: \"cooking\", set: { stage: 2 } }",
            "{ to: \"cooking\", set: { stage: \"+2\" } }"
        ),
        "SUI0127"
    ));
    // an invariant outside the int's range, and an initial state that contradicts the initial value
    assert!(has_code(
        &src.replace("with: { stage: 4 }", "with: { stage: 9 }"),
        "SUI0127"
    ));
    assert!(has_code(
        &src.replace("value: 1, min: 1", "value: 2, min: 1"),
        "SUI0127"
    ));
}

#[test]
fn independent_text_parts_are_not_multiplied() {
    // SUI-SPEC-M-INT-TEXT-INDEPENDENT
    let rules = rules_with_layers();
    let src = read("examples/screens/quote-summary.ts");
    // "Age 120, 5 kids, 36 months" is 26 cells, the coupled price "$290 / month" 12: both fit
    assert!(
        check_source("q.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("q.ts", &src, &rules)
    );
    let has = |s: &str, code: &str| {
        check_source("q.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // the line is exactly 26 cells wide at its widest: 25 columns are too narrow, 26 fit
    assert!(has(&src.replace("cols: 30 }", "cols: 25 }"), "SUI0109"));
    assert!(!has(&src.replace("cols: 30 }", "cols: 26 }"), "SUI0109"));
    // a sum over wide ints is checked as one number over its interval: the largest sum 2*120 + 3*36 + 40
    // is "388" (3 digits), so "$388 / month" is 12 cells
    let coupled = src.replace(
        "terms: [{ key: \"age\", times: 2 }, { key: \"kids\", times: 15 }]",
        "terms: [{ key: \"age\", times: 2 }, { key: \"months\", times: 3 }]",
    );
    assert!(check_source("q.ts", &coupled, &rules).is_empty());
    assert!(has(
        &coupled.replace(
            "variant: \"heading\", cols: 20",
            "variant: \"heading\", cols: 3"
        ),
        "SUI0109"
    ));
    // two parts that really share keys and have too many combinations are still rejected
    let both = src.replace("[\"Age \", val({ key: \"age\" }),", "[\"Age \", val({ terms: [{ key: \"age\" }, { key: \"months\" }, { key: \"kids\" }] }), val({ key: \"age\", times: 2 }),");
    assert!(has(&both, "SUI0124"));
}

#[test]
fn val_map_and_div_are_evaluated_and_checked() {
    // SUI-SPEC-M-VAL-MAP
    let rules = rules_with_layers();
    let src = read("examples/screens/mail-detail.ts");
    assert!(
        check_source("m.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("m.ts", &src, &rules)
    );
    let has = |s: &str, code: &str| {
        check_source("m.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // the longest subject "New pull request" is 16 cells: 15 columns is too narrow
    assert!(has(
        &src.replace(
            "variant: \"heading\", cols: 18",
            "variant: \"heading\", cols: 15"
        ),
        "SUI0109"
    ));
    // a missing entry for an option, and a map on something that is not a choice
    assert!(has(
        &src.replace(", m3: \"Statement ready\"", ""),
        "SUI0124"
    ));
    assert!(has(
        &src.replace(
            "val({ key: \"open\", map: { m1: \"Aiko\", m2: \"GitHub\", m3: \"Bank\" } })",
            "val({ key: \"temp\", map: { a: \"x\" } })"
        ),
        "SUI0124"
    ));
    // 45 C = 113 F: "113 deg F" is 9 cells, so 9 fit and 8 do not
    assert!(has(
        &src.replace(
            "when: { key: \"unit\", is: \"equals\", value: \"F\" }, cols: 10",
            "when: { key: \"unit\", is: \"equals\", value: \"F\" }, cols: 8"
        ),
        "SUI0109"
    ));
    assert!(has(&src.replace("div: 5,", "div: 0,"), "SUI0124"));
}

#[test]
fn images_and_icons_are_fixed_boxes_with_allowed_assets_and_alt_text() {
    // SUI-SPEC-M-IMAGE
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/photos.ts");
    assert!(
        check_source("p.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("p.ts", &src, &rules)
    );
    let l = safeui_check::machine_layouts("p.ts", &src, &rules);
    let r = |id: &str| l[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!((r("p1").w, r("p1").h), (96.0, 96.0));
    assert_eq!((r("i-menu").w, r("i-menu").h), (24.0, 24.0));
    let has = |s: &str, code: &str| {
        check_source("p.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    assert!(has(
        &src.replace("asset: `photo-${n}`", "asset: `nope-${n}`"),
        "SUI0128"
    ));
    assert!(has(
        &src.replace("name: \"menu\"", "name: \"burger\""),
        "SUI0128"
    ));
    assert!(has(
        &src.replace("alt: `Holiday photo ${n}`", "alt: \"\""),
        "SUI0129"
    ));
    assert!(has(
        &src.replace("label: \"Search\"", "label: \" \""),
        "SUI0129"
    ));
    assert!(has(
        &src.replace("width: 96, height: 96", "width: 0, height: 96"),
        "SUI0129"
    ));
    // three 96px photos with 8px gaps fit 360px; four do not
    let wide = src.replace(
        "row({ id: \"r1\", gap: space(2), children: [photo(1), photo(2), photo(3)] })",
        "row({ id: \"r1\", gap: space(2), children: [photo(1), photo(2), photo(3), photo(4)] })",
    );
    assert!(has(&wide, "SUI0118"));
    // rules lint rejects an asset that is neither https nor a relative path
    let mut bad = rules.clone();
    bad.assets
        .insert("evil".into(), "http://example.com/x.png".into());
    assert!(safeui_rules::lint(&bad)
        .iter()
        .any(|m| m.contains("assets.evil")));
    assert!(
        safeui_rules::lint(&rules).is_empty(),
        "{:?}",
        safeui_rules::lint(&rules)
    );
}

#[test]
fn guards_can_test_the_button_arg() {
    // SUI-SPEC-M-GUARD-ARG
    let rules = rules_with_layers();
    let src = read("examples/screens/quiz.ts");
    assert!(
        check_source("q.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("q.ts", &src, &rules)
    );
    let has = |s: &str, code: &str| {
        check_source("q.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // `$arg` is fine in a guard but not in a view condition
    assert!(has(
        &src.replace(
            "when: { key: \"score\", is: \"atLeast\", n: 2 }",
            "when: { key: \"$arg\", is: \"nonempty\" }"
        ),
        "SUI0110"
    ));
}

#[test]
fn guard_conditions_narrow_the_source_range_of_an_invariant_check() {
    // SUI-SPEC-M-STATE-INVARIANTS
    let rules = safeui_rules::parse(&read("safeui.rules.yaml")).unwrap();
    let src = read("examples/guide/counter.ts");
    assert!(
        check_source("c.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("c.ts", &src, &rules)
    );
    // `secs >= 2` makes `secs - 1` stay inside `with: { secs: [1, 9] }`; `>= 1` does not
    let loose = src.replace(
        "key: \"secs\", is: \"atLeast\", n: 2",
        "key: \"secs\", is: \"atLeast\", n: 1",
    );
    assert!(check_source("c.ts", &loose, &rules)
        .iter()
        .any(|d| d.code == "SUI0127"));
}

#[test]
fn set_works_on_plain_string_keys() {
    // SUI-SPEC-M-SET-STRING
    let rules = rules_with_layers();
    let src = read("examples/screens/message-composer.ts");
    assert!(
        check_source("m.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("m.ts", &src, &rules)
    );
    let has = |s: &str, code: &str| {
        check_source("m.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // adding to a string, a sender without arg, and a key that is not declared at all
    assert!(has(
        &src.replace(
            "set: { draft: \"\", last: \"yes\" }",
            "set: { draft: \"+1\", last: \"yes\" }"
        ),
        "SUI0123"
    ));
    assert!(has(&src.replace(", arg: \"off\" })", " })"), "SUI0123"));
    assert!(has(
        &src.replace("set: { draft: \"\", last: \"yes\" }", "set: { nope: \"\" }"),
        "SUI0123"
    ));
}

#[test]
fn button_labels_can_follow_a_value_in_a_fixed_box() {
    // SUI-SPEC-M-BUTTON-LABEL
    let rules = rules_with_layers();
    let src = read("examples/screens/settings-switches.ts");
    assert!(
        check_source("s.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("s.ts", &src, &rules)
    );
    let l = safeui_check::machine_layouts("s.ts", &src, &rules);
    // 3 columns * 8 + 32 = 56 wide, 40 high, whatever the label says
    assert_eq!(l.len(), 1, "no `when` pairs: one variant");
    let b = l[0].nodes.iter().find(|(i, _)| i == "r1-b").unwrap().1;
    assert_eq!((b.w, b.h), (56.0, 40.0));
    let has = |s: &str, code: &str| {
        check_source("s.ts", s, &rules)
            .iter()
            .any(|d| d.code == code)
    };
    // "Off" is 3 cells: 2 columns are too narrow; a value label without cols is not checkable
    assert!(has(
        &src.replace("cols: 3, onPress: ev", "cols: 2, onPress: ev"),
        "SUI0109"
    ));
    assert!(has(
        &src.replace("cols: 3, onPress: ev", "onPress: ev"),
        "SUI0124"
    ));
}

#[test]
fn invariant_violation_help_names_the_guard_that_fixes_it() {
    // SUI-SPEC-M-INVARIANT-HELP
    let rules = safeui_rules::parse(&read("safeui.rules.yaml")).unwrap();
    let src = read("examples/guide/counter.ts");
    // the guide example is fine; loosening its guard to `atLeast 1` lets `secs - 1` reach 0
    let loose = src.replace(
        "key: \"secs\", is: \"atLeast\", n: 2",
        "key: \"secs\", is: \"atLeast\", n: 1",
    );
    let d = check_source("c.ts", &loose, &rules);
    let hit = d.iter().find(|x| x.code == "SUI0127").expect("SUI0127");
    let help = hit.help.as_deref().unwrap();
    assert!(
        help.contains("atLeast") && help.contains("at least 2"),
        "{help}"
    );
    // and the explanation shows the guarded countdown
    assert!(safeui_check::explain::explain("SUI0127")
        .unwrap()
        .good
        .contains("atLeast"));
}

#[test]
fn computed_property_keys_are_evaluated_when_static() {
    // SUI-SPEC-M-EVAL-COMPUTED-KEY
    let rules = rules_with_layers();
    let src = read("examples/screens/toggle-rows.ts");
    assert!(
        check_source("t.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("t.ts", &src, &rules)
    );
    // the computed key really reached the set validation: an undeclared key in the helper argument is SUI0123
    let bad = src.replace("flip(\"dark\")", "flip(\"nope\")");
    assert!(
        check_source("t.ts", &bad, &rules)
            .iter()
            .any(|d| d.code == "SUI0123"),
        "{:?}",
        check_source("t.ts", &bad, &rules)
    );
    // JavaScript coerces an array key to "mail,sound,dark"; the set validation then rejects that key
    let obj = src.replace("set: { [key]: \"off\" }", "set: { [rows]: \"off\" }");
    let d = check_source("t.ts", &obj, &rules);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0123" && x.message.contains("mail,sound,dark")),
        "{d:?}"
    );
}

#[test]
fn builtins_are_evaluated_and_val_on_a_string_key_points_to_choice() {
    // SUI-SPEC-M-EVAL-BUILTINS, SUI-SPEC-M-VAL-KEY-HELP
    let rules = rules_with_layers();
    let view = |content: &str| {
        format!(
            "machine({{ id: \"m\", initial: \"a\", context: {{ plan: \"None\" }}, states: {{ a: {{ view: text({{ id: \"t\", content: {content}, cols: 8 }}), on: {{}} }} }} }});"
        )
    };
    let l = |content: &str| safeui_check::machine_layouts("m.ts", &view(content), &rules);
    // String/Number/Math produce the text the layout is computed from (cols fixes the width: check no SUI0105)
    for ok in [
        "String(7) + \"x\"",
        "String(Math.max(3, 9)) + \"%\"",
        "\"n\" + Number(\"4\")",
        "String(Math.round(2.5)) + String(Math.floor(2.9)) + String(Math.abs(-1))",
        "String(Math.sqrt(4))",
    ] {
        let d = check_source("m.ts", &view(ok), &rules);
        assert!(d.iter().all(|x| x.code != "SUI0105"), "{ok}: {d:?}");
        assert_eq!(l(ok).len(), 1);
    }
    // val on a plain string key: the help names choice
    let d = check_source("m.ts", &view("[val({ key: \"plan\" })]"), &rules);
    let hit = d.iter().find(|x| x.code == "SUI0124").expect("SUI0124");
    assert!(
        hit.help.as_deref().unwrap().contains("choice("),
        "{:?}",
        hit.help
    );
}

#[test]
fn arg_guards_narrow_the_senders_in_the_invariant_check() {
    // SUI-SPEC-M-GUARD-ARG-NARROW
    let rules = rules_with_layers();
    let src = read("examples/screens/day-states.ts");
    assert!(
        check_source("d.ts", &src, &rules).is_empty(),
        "{:?}",
        check_source("d.ts", &src, &rules)
    );
    // without the guard on the Tue branch every arg could reach `tue`: the invariant may break
    let unguarded = src.replacen("{ if: { key: \"$arg\", is: \"equals\", value: \"Tue\" }, to: \"tue\", set: { day: \"$arg\" } },
      { to: \"wed\", set: { day: \"$arg\" } }", "{ to: \"tue\", set: { day: \"$arg\" } }", 1);
    assert!(check_source("d.ts", &unguarded, &rules)
        .iter()
        .any(|d| d.code == "SUI0127"));
}

#[test]
fn conditions_on_one_key_give_one_variant_per_value() {
    // SUI-SPEC-M-WHEN-BY-VALUE
    let rules = rules_with_layers();
    let src = read("examples/screens/day-highlight.ts");
    let d = check_source("h.ts", &src, &rules);
    assert!(d.is_empty(), "exhaustive and clean: {d:?}");
    let l = safeui_check::machine_layouts("h.ts", &src, &rules);
    // 21 days -> 21 variants (every `equals` atom true for exactly one day); 42 atoms collapse to the key's values
    assert_eq!(
        l.len(),
        21,
        "{:?}",
        l.iter().map(|s| &s.state).collect::<Vec<_>>()
    );
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    let d7 = l.iter().find(|s| s.context["day"] == "d7").unwrap();
    assert!(has(d7, "on-d7") && !has(d7, "off-d7") && has(d7, "off-d8") && !has(d7, "on-d8"));
    // independent keys still multiply: 5 boolean keys -> 32 variants, still exhaustive (no SUI0116)
    let five = (0..5)
        .map(|i| format!("text({{ id: \"t{i}\", content: \"x\", when: {{ key: \"k{i}\", is: \"nonempty\" }} }})"))
        .collect::<Vec<_>>()
        .join(", ");
    let ctx = (0..5)
        .map(|i| format!("k{i}: \"\""))
        .collect::<Vec<_>>()
        .join(", ");
    let m = format!("machine({{ id: \"m\", initial: \"a\", context: {{ {ctx} }}, states: {{ a: {{ view: stack({{ id: \"r\", gap: space(1), children: [{five}] }}), on: {{}} }} }} }});");
    assert!(check_source("m.ts", &m, &rules)
        .iter()
        .all(|d| d.code != "SUI0116"));
    assert_eq!(safeui_check::machine_layouts("m.ts", &m, &rules).len(), 32);
}

#[test]
fn bounded_text_declares_and_enforces_its_length() {
    // SUI-SPEC-M-TEXT-BOUND
    let m = |ctx: &str, extra: &str| {
        format!(
            "machine({{ id: \"m\", initial: \"a\", context: {{ {ctx} }}, states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [button({{ id: \"b\", label: \"Go\", onPress: \"go\", arg: \"toolongvalue\" }})] }}), on: {{ go: {extra} }} }} }} }});"
        )
    };
    let ok = m("name: t.text({ value: \"ann\", maxLen: 8 })", "\"a\"");
    assert!(run(&ok).is_empty(), "{:?}", run(&ok));
    for (src, what) in [
        (
            m("name: t.text({ value: \"ann\", maxLen: 0 })", "\"a\""),
            "maxLen 0",
        ),
        (
            m("name: t.text({ value: \"annabelle\", maxLen: 4 })", "\"a\""),
            "initial too long",
        ),
        (
            m(
                "name: t.text({ value: \"\", maxLen: 4 })",
                " { to: \"a\", set: { name: \"far too long\" } }",
            ),
            "literal too long",
        ),
        (
            m(
                "name: t.text({ value: \"\", maxLen: 4 })",
                " { to: \"a\", set: { name: \"$arg\" } }",
            ),
            "arg too long",
        ),
    ] {
        let d = run(&src);
        assert!(d.iter().any(|x| x.code == "SUI0123"), "{what}: {d:?}");
    }
}

#[test]
fn function_reducers_are_run_over_the_declared_domain() {
    // SUI-SPEC-M-FN-SET
    let src = |f: &str, range: &str| {
        format!(
            "const f = fn({f});\nmachine({{ id: \"m\", initial: \"a\", context: {{ n: t.int({{ value: 0, min: 0, max: {range} }}) }}, states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [button({{ id: \"b\", label: \"Go\", onPress: \"go\" }})] }}), on: {{ go: {{ to: \"a\", set: {{ n: f }} }} }} }} }} }});"
        )
    };
    // a clamped increment is proven over 0..9
    let ok = run(&src("(cur: number) => Math.min(9, cur + 1)", "9"));
    assert!(ok.is_empty(), "{ok:?}");
    // an unclamped one fails on the last value, with the concrete input
    let bad = run(&src("(cur: number) => cur + 1", "9"));
    assert_eq!(codes(&bad), vec!["SUI0131"], "{bad:?}");
    assert!(bad[0].message.contains("[9,null]"), "{}", bad[0].message);
    // a throwing function
    let t = run(&src(
        "(cur: number) => { if (cur === 3) throw new Error('three'); return cur; }",
        "9",
    ));
    assert!(
        t.iter()
            .any(|d| d.code == "SUI0131" && d.message.contains("three")),
        "{t:?}"
    );
    // a domain over 4096 inputs is sampled, so it is needs_review rather than a pass
    let big = run(&src("(cur: number) => cur", "100000"));
    assert_eq!(codes(&big), vec!["SUI0132"], "{big:?}");
    assert_eq!(big[0].severity, Severity::NeedsReview);
}

#[test]
fn a_guard_narrows_the_inputs_of_a_set_function() {
    // SUI-SPEC-M-FN-SET
    let src = r#"const f = fn((cur: number) => cur + 1);
machine({ id: "m", initial: "a", context: { n: t.int({ value: 0, min: 0, max: 9 }) }, states: { a: {
  view: stack({ id: "root", gap: space(1), children: [button({ id: "b", label: "Go", onPress: "go" })] }),
  on: { go: [ { if: { key: "n", is: "atLeast", n: 9 }, to: "a" }, { to: "a", set: { n: f } } ] } } } });"#;
    let d = run(src);
    assert!(
        d.is_empty(),
        "the guard keeps cur below 9, so cur + 1 stays in range: {d:?}"
    );
    let unguarded = src.replace(
        "{ if: { key: \"n\", is: \"atLeast\", n: 9 }, to: \"a\" }, ",
        "",
    );
    assert_eq!(codes(&run(&unguarded)), vec!["SUI0131"]);
}

fn derived_src(fnbody: &str, options: &str, from_ctx: &str, from: &str, extra: &str) -> String {
    format!(
        "const f = fn({fnbody});\nmachine({{ id: \"m\", initial: \"a\", context: {{ {from_ctx} }}, derived: {{ status: t.derive({{ from: [{from}], options: [{options}], fn: f }}) }}, states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [text({{ id: \"lbl\", content: \"Low\", cols: 6, when: {{ key: \"status\", is: \"equals\", value: \"low\" }} }}), text({{ id: \"lbl2\", content: \"High\", cols: 6, when: {{ key: \"status\", is: \"equals\", value: \"high\" }} }}, ), button({{ id: \"b\", label: \"Go\", onPress: \"go\" }})] }}), on: {{ go: {extra} }} }} }} }});"
    )
}

#[test]
fn derived_values_are_checked_over_the_domain_of_their_inputs() {
    // SUI-SPEC-M-DERIVED
    let ctx = "qty: t.int({ value: 0, min: 0, max: 9 })";
    let ok = derived_src(
        "(c: { qty: number }) => (c.qty < 5 ? \"low\" : \"high\")",
        "\"low\", \"high\"",
        ctx,
        "\"qty\"",
        "\"a\"",
    );
    assert!(run(&ok).is_empty(), "{:?}", run(&ok));
    // an option nothing produces
    let dead = derived_src(
        "(c: { qty: number }) => \"low\"",
        "\"low\", \"high\"",
        ctx,
        "\"qty\"",
        "\"a\"",
    );
    let d = run(&dead);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0133" && x.message.contains("`high`")),
        "{d:?}"
    );
    // a result outside the options
    let wild = derived_src(
        "(c: { qty: number }) => (c.qty > 7 ? \"huge\" : \"low\")",
        "\"low\", \"high\"",
        ctx,
        "\"qty\"",
        "\"a\"",
    );
    let d = run(&wild);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0131" && x.message.contains("\"qty\":8")),
        "{d:?}"
    );
    // a derived key cannot be set
    let set = derived_src(
        "(c: { qty: number }) => (c.qty < 5 ? \"low\" : \"high\")",
        "\"low\", \"high\"",
        ctx,
        "\"qty\"",
        "{ to: \"a\", set: { status: \"low\" } }",
    );
    assert!(
        run(&set).iter().any(|x| x.code == "SUI0123"),
        "{:?}",
        run(&set)
    );
    // a text input cannot be enumerated: the check is sampled and says so
    let txt = derived_src(
        "(c: { name: string }) => (c.name.length < 3 ? \"low\" : \"high\")",
        "\"low\", \"high\"",
        "name: t.text({ value: \"\", maxLen: 12 })",
        "\"name\"",
        "\"a\"",
    );
    let d = run(&txt);
    assert_eq!(codes(&d), vec!["SUI0132"], "{d:?}");
    assert_eq!(d[0].severity, Severity::NeedsReview);
}

#[test]
fn booking_form_checks_every_error_state_of_a_cross_field_validation() {
    // SUI-SPEC-M-DERIVED, SUI-SPEC-M-FN-SET
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let run_ex = |s: &str| check_source("booking-form.ts", s, &rules);
    let src = read("examples/apps2/booking-form.ts");
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // an error state the function can no longer produce is reported (the message would never be shown)
    let dead = src.replace("c.nights < 2", "c.nights < 0");
    assert!(
        run_ex(&dead)
            .iter()
            .any(|d| d.code == "SUI0133" && d.message.contains("suiteMinTwoNights")),
        "{:?}",
        run_ex(&dead)
    );
    // a decrement that can leave the range is caught with the failing input
    let wild = src.replace("Math.max(1, cur - 1)", "cur - 1");
    assert!(
        run_ex(&wild)
            .iter()
            .any(|d| d.code == "SUI0131" && d.message.contains("[1,null]")),
        "{:?}",
        run_ex(&wild)
    );
}

#[test]
fn a_resource_must_be_rendered_in_every_state_of_it() {
    // SUI-SPEC-M-RESOURCE
    let page = |nodes: &str, extra: &str| {
        format!(
            "machine({{ id: \"m\", initial: \"a\", resources: {{ todos: resource({{ load: \"go\" }}) }}, states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [{nodes}] }}), on: {{ go: {extra} }} }} }} }});"
        )
    };
    let shown = |v: &str| {
        format!("text({{ id: \"t-{v}\", content: \"{v}\", cols: 8, when: {{ key: \"todos\", is: \"equals\", value: \"{v}\" }} }})")
    };
    let all = ["loading", "empty", "ok", "error", "timeout"]
        .map(shown)
        .join(", ");
    let retry = |v: &str| {
        format!("button({{ id: \"r-{v}\", label: \"Retry\", onPress: \"go\", when: {{ key: \"todos\", is: \"equals\", value: \"{v}\" }} }})")
    };
    let btn = format!(
        "button({{ id: \"b\", label: \"Go\", onPress: \"go\" }}), {}, {}",
        retry("error"),
        retry("timeout")
    );
    let btn = btn.as_str();
    let good = page(&format!("{all}, {btn}"), "\"a\"");
    assert!(run(&good).is_empty(), "{:?}", run(&good));
    // forgetting the error screen
    let some = ["loading", "empty", "ok", "timeout"].map(shown).join(", ");
    let plain = format!(
        "{some}, button({{ id: \"b\", label: \"Go\", onPress: \"go\" }}), {}",
        retry("timeout")
    );
    let d = run(&page(&plain, "\"a\""));
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0134" && x.message.contains("`error`")),
        "{d:?}"
    );
    // the environment owns the value
    let d = run(&page(
        &format!("{all}, {btn}"),
        "{ to: \"a\", set: { todos: \"ok\" } }",
    ));
    assert!(d.iter().any(|x| x.code == "SUI0123"), "{d:?}");
}

#[test]
fn a_resource_needs_a_load_event_a_retry_and_a_bounded_retry_count() {
    // SUI-SPEC-M-RESOURCE-PROTOCOL
    let page = |res: &str, children: &str, on: &str| {
        format!(
            "machine({{ id: \"m\", initial: \"a\", resources: {{ todos: resource({res}) }}, states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [{children}] }}), on: {{ {on} }} }} }} }});"
        )
    };
    let shown = |v: &str| {
        format!("text({{ id: \"t-{v}\", content: \"{v}\", cols: 8, when: {{ key: \"todos\", is: \"equals\", value: \"{v}\" }} }})")
    };
    let all = ["loading", "empty", "ok", "error", "timeout"]
        .map(shown)
        .join(", ");
    let retry = |v: &str| {
        format!("button({{ id: \"r-{v}\", label: \"Retry\", onPress: \"go\", when: {{ key: \"todos\", is: \"equals\", value: \"{v}\" }} }})")
    };
    let both = format!("{all}, {}, {}", retry("error"), retry("timeout"));
    let good = page("{ load: \"go\", retry: { max: 3 } }", &both, "go: \"a\"");
    assert!(run(&good).is_empty(), "{:?}", run(&good));
    // no load event declared
    let d = run(&page("{}", &both, "go: \"a\""));
    assert!(d.iter().any(|x| x.code == "SUI0135"), "{d:?}");
    // declared but nobody handles it
    let d = run(&page("{ load: \"nobody\" }", &both, "go: \"a\""));
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0135" && x.message.contains("nobody")),
        "{d:?}"
    );
    // the timeout rendering has no retry button
    let only_error = format!("{all}, {}", retry("error"));
    let d = run(&page("{ load: \"go\" }", &only_error, "go: \"a\""));
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0136" && x.message.contains("`timeout`")),
        "{d:?}"
    );
    // retries are bounded
    let d = run(&page(
        "{ load: \"go\", retry: { max: 1000 } }",
        &both,
        "go: \"a\"",
    ));
    assert!(d.iter().any(|x| x.code == "SUI0137"), "{d:?}");
}

#[test]
fn failure_kinds_each_need_a_rendering_and_their_own_recovery() {
    // SUI-SPEC-M-RESOURCE-ERRORS
    let page = |errors: &str, with_login: bool, drop: &str| {
        let shown = |v: &str| {
            format!("text({{ id: \"t-{v}\", content: \"{v}\", cols: 20, when: {{ key: \"todos\", is: \"equals\", value: \"{v}\" }} }})")
        };
        let btn = |v: &str, ev: &str| {
            format!("button({{ id: \"b-{v}\", label: \"Act\", onPress: \"{ev}\", when: {{ key: \"todos\", is: \"equals\", value: \"{v}\" }} }})")
        };
        let mut kids: Vec<String> = [
            "loading",
            "empty",
            "ok",
            "timeout",
            "error.unauthorized",
            "error.network",
        ]
        .iter()
        .filter(|v| **v != drop)
        .map(|v| shown(v))
        .collect();
        kids.push(btn("timeout", "load"));
        kids.push(btn("error.network", "load"));
        if drop != "error.unauthorized" {
            kids.push(btn(
                "error.unauthorized",
                if with_login { "login" } else { "load" },
            ));
        }
        let on = if with_login {
            "load: \"a\", login: \"a\""
        } else {
            "load: \"a\""
        };
        format!(
            "machine({{ id: \"m\", initial: \"a\", resources: {{ todos: resource({{ load: \"load\", errors: {errors} }}) }}, states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [{}] }}), on: {{ {on} }} }} }} }});",
            kids.join(", ")
        )
    };
    let errors = "{ unauthorized: { recover: \"login\" }, network: {} }";
    assert!(
        run(&page(errors, true, "")).is_empty(),
        "{:?}",
        run(&page(errors, true, ""))
    );
    // a kind with no rendering
    let d = run(&page(errors, true, "error.unauthorized"));
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0134" && x.message.contains("error.unauthorized")),
        "{d:?}"
    );
    // unauthorized must be recovered by login, not by reload
    let d = run(&page(errors, false, ""));
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0136" && x.message.contains("login"))
            || d.iter().any(|x| x.code == "SUI0135"),
        "{d:?}"
    );
}

#[test]
fn scroll_viewport_clips_its_content_to_the_declared_box() {
    // SUI-SPEC-M-SCROLL
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/scroll-list.ts");
    assert!(check_source("scroll-list.ts", &src, &rules).is_empty());
    let l = safeui_check::machine_layouts("scroll-list.ts", &src, &rules);
    let get = |id: &str| l[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    // the box is 100px tall whatever it contains
    assert_eq!(get("viewport").h, 100.0);
    // the first rows are visible, a row cut by the edge has only its visible part, the rest are clipped away
    assert_eq!(get("row-1").h, 20.0);
    assert!(get("row-4").h < 20.0 && get("row-4").h > 0.0);
    assert_eq!((get("row-12").w, get("row-12").h), (0.0, 0.0));
    // content below the viewport is placed after the box, not after the 12 rows
    assert_eq!(get("more").y, get("viewport").y + 100.0 + 12.0);
    // a non-positive viewport is rejected
    let bad = src.replace("scroll: 100", "scroll: 0");
    assert!(check_source("scroll-list.ts", &bad, &rules)
        .iter()
        .any(|d| d.code == "SUI0105"));
}

#[test]
fn a_list_is_checked_for_every_length_up_to_its_maximum() {
    // SUI-SPEC-M-LIST
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/paged-table.ts");
    let run_ex = |s: &str| check_source("paged-table.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // layouts exist for the empty list, the full list, and the lengths between
    let l = safeui_check::machine_layouts("paged-table.ts", &src, &rules);
    let has = |l: &safeui_check::machine_check::StateLayout, id: &str| {
        l.nodes.iter().any(|(i, _)| i == id)
    };
    assert!(
        l.iter().any(|s| has(s, "none") && !has(s, "row-0")),
        "the empty list is laid out"
    );
    assert!(
        l.iter().any(|s| has(s, "row-7") && !has(s, "none")),
        "the full list is laid out"
    );
    for n in 0..8 {
        assert!(
            l.iter()
                .any(|s| has(s, &format!("row-{n}")) && !has(s, &format!("row-{}", n + 1))),
            "a layout with exactly {} rows",
            n + 1
        );
    }
    // an item template that reuses an id is a duplicate in every non-empty length
    let dup = src.replace("id: `del-${i}`", "id: \"del\"");
    assert!(
        run_ex(&dup).iter().any(|d| d.code == "SUI0103"),
        "{:?}",
        run_ex(&dup)
    );
    // an item that is too wide for its fixed cell shows up in the layouts too
    let tight = src.replace("cols: 6 }", "cols: 2 }");
    assert!(!run_ex(&tight).is_empty(), "cols 2 is too narrow for `Flo`");
    // a maximum out of range is a staging error
    let big = src.replace("max: 8", "max: 500");
    assert!(
        run_ex(&big).iter().any(|d| d.code == "SUI0130"),
        "{:?}",
        run_ex(&big)
    );
}

#[test]
fn a_list_count_must_fit_the_lists_maximum() {
    // SUI-SPEC-M-LIST
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/paged-table.ts");
    let run_ex = |s: &str| check_source("paged-table.ts", s, &rules);
    let too_big = src.replace("max: 8 }) },", "max: 20 }) },");
    assert!(
        run_ex(&too_big)
            .iter()
            .any(|d| d.code == "SUI0138" && d.message.contains("at most 8")),
        "{:?}",
        run_ex(&too_big)
    );
    let negative = src.replace("value: 3, min: 0, max: 8", "value: 3, min: -1, max: 8");
    assert!(
        run_ex(&negative)
            .iter()
            .any(|d| d.code == "SUI0138" && d.message.contains("negative")),
        "{:?}",
        run_ex(&negative)
    );
}

#[test]
fn data_driven_text_is_laid_out_at_its_worst_case_and_overflow_is_a_declared_policy() {
    // SUI-SPEC-M-TEXT-POLICY
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/profile-card.ts");
    let run_ex = |s: &str| check_source("profile-card.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // without `narrow`, 12 characters can be 24 cells wide
    let wide = src.replace(", narrow: true", "");
    assert!(
        run_ex(&wide)
            .iter()
            .any(|d| d.code == "SUI0109" && d.message.contains("`name`")),
        "{:?}",
        run_ex(&wide)
    );
    // a text that can overflow without a declared policy is an error
    let silent = src.replace(", overflow: \"ellipsis\"", "");
    assert!(
        run_ex(&silent)
            .iter()
            .any(|d| d.code == "SUI0109" && d.message.contains("`bio`")),
        "{:?}",
        run_ex(&silent)
    );
    // a bad policy name is rejected
    let bad = src.replace("\"ellipsis\"", "\"fade\"");
    assert!(
        run_ex(&bad).iter().any(|d| d.code == "SUI0105"),
        "{:?}",
        run_ex(&bad)
    );
}

#[test]
fn a_list_from_a_resource_is_checked_in_every_state_of_the_resource() {
    // SUI-SPEC-M-LIST-RESOURCE
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/todo-resource.ts");
    let run_ex = |s: &str| check_source("todo-resource.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // the list supplies ok and empty renderings; forgetting the auth failure is reported by name
    let no_auth = src
        .replace(
            "          note(\"err-auth\", \"Please sign in again\", \"error.unauthorized\"),\n",
            "",
        )
        .replace(
            "          retry(\"login\", \"Sign in\", \"login\", \"error.unauthorized\"),\n",
            "",
        );
    assert!(
        run_ex(&no_auth)
            .iter()
            .any(|d| d.code == "SUI0134" && d.message.contains("error.unauthorized")),
        "{:?}",
        run_ex(&no_auth)
    );
    // an empty state that is never drawn
    let no_empty = src.replace("            empty: text({ id: \"empty\", content: \"Nothing to do\", cols: 14, color: color(\"text\") }),\n", "");
    assert!(
        run_ex(&no_empty)
            .iter()
            .any(|d| d.code == "SUI0134" && d.message.contains("`empty`")),
        "{:?}",
        run_ex(&no_empty)
    );
    // a sign-in failure with no sign-in button
    let no_login = src.replace(
        "          retry(\"login\", \"Sign in\", \"login\", \"error.unauthorized\"),\n",
        "",
    );
    assert!(
        run_ex(&no_login)
            .iter()
            .any(|d| d.code == "SUI0136" && d.message.contains("login")),
        "{:?}",
        run_ex(&no_login)
    );
    // the list rows only appear while the resource is ok
    let l = safeui_check::machine_layouts("todo-resource.ts", &src, &rules);
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    assert!(
        l.iter().any(|s| has(s, "todo-4")),
        "the full list is laid out"
    );
    assert!(
        l.iter().any(|s| has(s, "loading") && !has(s, "todo-0")),
        "loading shows no rows"
    );
    assert!(
        l.iter().any(|s| has(s, "empty") && !has(s, "todo-0")),
        "empty shows the message only"
    );
}

#[test]
fn a_load_button_shown_while_loading_needs_a_concurrency_policy() {
    // SUI-SPEC-M-RESOURCE-CONCURRENCY
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/todo-resource.ts");
    let run_ex = |s: &str| check_source("todo-resource.ts", s, &rules);
    // a refresh button that stays visible while loading
    let with_button = src.replace(
        "          retry(\"retry-timeout\", \"Retry\", \"load\", \"timeout\"),\n",
        "          retry(\"retry-timeout\", \"Retry\", \"load\", \"timeout\"),\n          retry(\"refresh\", \"Refresh\", \"load\", \"loading\"),\n",
    );
    let d = run_ex(&with_button);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0139" && x.message.contains("in flight")),
        "{d:?}"
    );
    // declaring a policy accepts it
    let latest = with_button.replace(
        "retry: { max: 2 },",
        "retry: { max: 2 },\n      concurrency: \"latest\",",
    );
    assert!(run_ex(&latest).is_empty(), "{:?}", run_ex(&latest));
    // `ignore` makes the visible button a dead button
    let ignore = with_button.replace(
        "retry: { max: 2 },",
        "retry: { max: 2 },\n      concurrency: \"ignore\",",
    );
    assert!(
        run_ex(&ignore)
            .iter()
            .any(|x| x.code == "SUI0139" && x.message.contains("does nothing")),
        "{:?}",
        run_ex(&ignore)
    );
    // an unknown policy
    let bad = src.replace(
        "retry: { max: 2 },",
        "retry: { max: 2 },\n      concurrency: \"fast\",",
    );
    assert!(
        run_ex(&bad).iter().any(|x| x.code == "SUI0105"),
        "{:?}",
        run_ex(&bad)
    );
}

#[test]
fn scenarios_run_against_the_machine_and_report_the_failing_step() {
    // SUI-SPEC-M-SCENARIO
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/todo-resource.ts");
    let run_ex = |s: &str| check_source("todo-resource.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // a wrong expectation names the step
    let wrong = src.replace(
        "hidden: [\"todo-3\", \"loading\", \"empty\"]",
        "hidden: [\"todo-2\"]",
    );
    let d = run_ex(&wrong);
    let f = d.iter().find(|x| x.code == "SUI0140").expect("SUI0140");
    assert!(
        f.message.contains("three todos arrive") && f.message.contains("step 4"),
        "{}",
        f.message
    );
    assert_eq!(
        f.repro_path,
        vec!["press load", "expect", "todos answers ok", "expect"]
    );
    // an answer with no request in flight
    let orphan = src.replace(
        "        { press: \"load\" },\n        { respond: \"todos\", as: \"empty\", with: { count: 0 } },",
        "        { respond: \"todos\", as: \"empty\", with: { count: 0 } },",
    );
    assert!(
        run_ex(&orphan)
            .iter()
            .any(|x| x.code == "SUI0140" && x.message.contains("no request is in flight")),
        "{:?}",
        run_ex(&orphan)
    );
    // a press the state does not handle
    let dead = src.replace("{ press: \"login\" },", "{ press: \"logout\" },");
    assert!(
        run_ex(&dead)
            .iter()
            .any(|x| x.code == "SUI0140" && x.message.contains("not handled")),
        "{:?}",
        run_ex(&dead)
    );
    // an outcome the resource does not have
    let unknown = src.replace("as: \"error.unauthorized\"", "as: \"error.gone\"");
    assert!(
        run_ex(&unknown)
            .iter()
            .any(|x| x.code == "SUI0140" && x.message.contains("not an answer")),
        "{:?}",
        run_ex(&unknown)
    );
}

#[test]
fn scenarios_drive_time_and_derived_values() {
    // SUI-SPEC-M-SCENARIO
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = r#"const f = fn((c: { n: number }) => (c.n >= 2 ? "full" : "some"));
machine({ id: "m", initial: "a",
  context: { n: t.int({ value: 0, min: 0, max: 3 }) },
  derived: { fill: t.derive({ from: ["n"], options: ["some", "full"], fn: f }) },
  scenarios: [{ name: "fills up then times out", steps: [
    { expect: { ctx: { fill: "some" } } },
    { press: "add" }, { press: "add" },
    { expect: { ctx: { n: "2", fill: "full" } } },
    { tick: 400 }, { expect: { state: "a" } },
    { tick: 700 }, { expect: { state: "b", visible: ["done"] } },
  ] }],
  states: {
    a: { view: stack({ id: "root", gap: space(1), children: [text({ id: "t", content: "x", cols: 2, when: { key: "fill", is: "equals", value: "some" } }), text({ id: "t2", content: "y", cols: 2, when: { key: "fill", is: "equals", value: "full" } }), button({ id: "b", label: "Add", onPress: "add" })] }),
      on: { add: { to: "a", set: { n: "+1" } } }, after: { ms: 1000, to: "b" } },
    b: { view: stack({ id: "root", gap: space(1), children: [text({ id: "done", content: "Done", cols: 4 })] }), on: {} },
  } });"#;
    let d = check_source("m.ts", src, &rules);
    assert!(d.is_empty(), "{d:?}");
    let early = src.replace("{ tick: 700 }", "{ tick: 500 }");
    assert!(check_source("m.ts", &early, &rules)
        .iter()
        .any(|x| x.code == "SUI0140" && x.message.contains("expected state `b`")));
}

#[test]
fn routes_are_proven_to_correspond_to_states() {
    // SUI-SPEC-M-ROUTE
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/routed-shop.ts");
    let run_ex = |s: &str| check_source("routed-shop.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // a literal that a choice param also accepts is ambiguous, with the URL named
    let amb = src.replace(
        "{ path: \"/about\", state: \"about\", title: \"About us\" },",
        "{ path: \"/about\", state: \"about\", title: \"About us\" },\n    { path: \"/shop/new\", state: \"about\", title: \"x\" },",
    );
    let d = run_ex(&amb);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0142" && x.message.contains("/shop/new")),
        "{d:?}"
    );
    // a param that is not declared
    let undeclared = src.replace(
        "{ path: \"/items/:id\", state: \"detail\", title: \"Item\" }",
        "{ path: \"/items/:slug\", state: \"detail\", title: \"Item\" }",
    );
    assert!(
        run_ex(&undeclared)
            .iter()
            .any(|x| x.code == "SUI0141" && x.message.contains(":slug")),
        "{:?}",
        run_ex(&undeclared)
    );
    // an unknown state, a malformed path
    let ghost = src.replace(
        "state: \"about\", title: \"About us\" }",
        "state: \"ghost\", title: \"About us\" }",
    );
    assert!(run_ex(&ghost)
        .iter()
        .any(|x| x.code == "SUI0141" && x.message.contains("ghost")));
    let bad = src.replace("\"/about\"", "\"about\"");
    assert!(run_ex(&bad)
        .iter()
        .any(|x| x.code == "SUI0141" && x.message.contains("starts with `/`")));
    // no page for unknown URLs
    let no_nf = src.replace("  notFound: \"missing\",\n", "");
    assert!(
        run_ex(&no_nf).iter().any(|x| x.code == "SUI0143"),
        "{:?}",
        run_ex(&no_nf)
    );
    // a bounded text param survives awkward characters
    let slug = src
        .replace("    tab: t.choice", "    slug: t.text({ value: \"a\", maxLen: 8 }),\n    tab: t.choice")
        .replace("{ path: \"/about\", state: \"about\", title: \"About us\" },", "{ path: \"/about\", state: \"about\", title: \"About us\" },\n    { path: \"/p/:slug\", state: \"about\", title: \"p\" },");
    assert!(run_ex(&slug).is_empty(), "{:?}", run_ex(&slug));
    // a routed state is reachable by URL (no SUI0101 for `tabs`, which no button leads to)
    assert!(!run_ex(&src).iter().any(|x| x.code == "SUI0101"));
}

#[test]
fn every_declared_viewport_is_checked_and_new_problems_name_the_size() {
    // SUI-SPEC-M-VIEWPORTS
    let src = "machine({ id: \"m\", initial: \"a\", states: { a: { view: stack({ id: \"root\", fill: true, padding: space(2), gap: space(1), children: [row({ id: \"r\", gap: space(1), children: [text({ id: \"t\", content: \"x\", cols: 40 }), button({ id: \"b\", label: \"Go\", onPress: \"go\" })] })] }), on: { go: \"a\" } } } });";
    let base = "version: 1\npalette: [primary]\nspace_steps: [0, 1, 2]\nforbidden_apis: []\nforbidden_props: []\n";
    let wide =
        safeui_rules::parse(&format!("{base}viewport: {{ width: 800, height: 600 }}\n")).unwrap();
    assert!(
        check_source("m.ts", src, &wide).is_empty(),
        "fits at 800 wide"
    );
    let both = safeui_rules::parse(&format!(
        "{base}viewport: {{ width: 800, height: 600 }}\nviewports: [{{ width: 360, height: 640 }}]\n"
    ))
    .unwrap();
    let d = check_source("m.ts", src, &both);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0118" && x.message.starts_with("[360x640]")),
        "{d:?}"
    );
    assert_eq!(d[0].repro_path[0], "viewport: 360x640");
    // a zero side is a lint problem
    let bad =
        safeui_rules::parse(&format!("{base}viewports: [{{ width: 0, height: 5 }}]\n")).unwrap();
    assert!(safeui_rules::lint(&bad)
        .iter()
        .any(|p| p.contains("viewports")));
}

#[test]
fn contrast_is_checked_in_every_theme() {
    // SUI-SPEC-M-THEMES
    let src = "machine({ id: \"m\", initial: \"a\", states: { a: { view: stack({ id: \"root\", gap: space(1), children: [text({ id: \"t\", content: \"Hello\", color: color(\"text\") })] }), on: {} } } });";
    let base = "version: 1\npalette: [text, primary]\nspace_steps: [1]\nforbidden_apis: []\nforbidden_props: []\ncolors: { text: \"#202124\", primary: \"#1967d2\" }\n";
    let light = safeui_rules::parse(base).unwrap();
    assert!(check_source("m.ts", src, &light).is_empty());
    // dark page with the same dark text colour: unreadable in that theme only
    let themed =
        safeui_rules::parse(&format!("{base}themes:\n  dark: {{ page: \"#202124\" }}\n")).unwrap();
    let d = check_source("m.ts", src, &themed);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0111" && x.message.starts_with("[theme dark]")),
        "{d:?}"
    );
    assert_eq!(d[0].repro_path[0], "theme: dark");
    // the dark theme remaps the text colour: readable again
    let fixed = safeui_rules::parse(&format!(
        "{base}themes:\n  dark: {{ page: \"#202124\", colors: {{ text: \"#e8eaed\" }} }}\n"
    ))
    .unwrap();
    assert!(
        check_source("m.ts", src, &fixed).is_empty(),
        "{:?}",
        check_source("m.ts", src, &fixed)
    );
}

#[test]
fn controls_need_accessible_names() {
    // SUI-SPEC-M-A11Y
    let view = |kids: &str| {
        format!("machine({{ id: \"m\", initial: \"a\", context: {{ k: \"\" }}, states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [{kids}] }}), on: {{ go: \"a\", e: \"a\" }} }} }} }});")
    };
    let ok = view("button({ id: \"b\", label: \"Go\", onPress: \"go\" }), input({ id: \"i\", label: \"Email\", bind: \"k\", onInput: \"e\" })");
    assert!(run(&ok).is_empty(), "{:?}", run(&ok));
    let placeholder_only =
        view("input({ id: \"i\", placeholder: \"Email\", bind: \"k\", onInput: \"e\" })");
    assert!(
        run(&placeholder_only).is_empty(),
        "{:?}",
        run(&placeholder_only)
    );
    let unnamed = run(&view("input({ id: \"i\", bind: \"k\", onInput: \"e\" })"));
    assert!(unnamed.iter().any(|d| d.code == "SUI0151"), "{unnamed:?}");
    let silent = run(&view("button({ id: \"b\", label: \"\", onPress: \"go\" })"));
    assert!(silent.iter().any(|d| d.code == "SUI0150"), "{silent:?}");
}

#[test]
fn islands_are_trusted_through_a_contract_and_counted() {
    // SUI-SPEC-M-ISLAND
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/map-island.ts");
    let run_ex = |s: &str, r: &safeui_rules::Rules| check_source("map-island.ts", s, r);
    assert!(
        run_ex(&src, &rules).is_empty(),
        "{:?}",
        run_ex(&src, &rules)
    );
    // the island is a fixed box: layout uses its declared size
    let l = safeui_check::machine_layouts("map-island.ts", &src, &rules);
    let m = l[0].nodes.iter().find(|(i, _)| i == "map").unwrap().1;
    assert_eq!((m.w, m.h), (280.0, 200.0));
    // an event nobody handles
    let lost = src.replace("\"pick-shop\": \"map\", ", "");
    assert!(
        run_ex(&lost, &rules).iter().any(|d| d.code == "SUI0152"),
        "{:?}",
        run_ex(&lost, &rules)
    );
    // trusted on faith: needs_review
    let untested = src.replace(", tested: \"tests/map.contract.ts\"", "");
    let d = run_ex(&untested, &rules);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0153" && x.severity == Severity::NeedsReview),
        "{d:?}"
    );
    // a limit on how much of the app is trusted
    let mut limited = rules.clone();
    limited.max_islands = Some(0);
    assert!(run_ex(&src, &limited).iter().any(|d| d.code == "SUI0154"));
    // the trust report lists it
    let report = safeui_check::trust_report("map-island.ts", &src);
    assert_eq!(report.len(), 1);
    assert_eq!(
        (report[0].component.as_str(), report[0].tested.as_deref()),
        ("map", Some("tests/map.contract.ts"))
    );
}

#[test]
fn environment_keys_are_owned_by_the_environment_and_scripted_by_scenarios() {
    // SUI-SPEC-M-ENVIRONMENT
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/todo-resource.ts");
    let run_ex = |s: &str| check_source("todo-resource.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // the offline banner is laid out in both values of `online`
    let l = safeui_check::machine_layouts("todo-resource.ts", &src, &rules);
    let has = |s: &safeui_check::machine_check::StateLayout, id: &str| {
        s.nodes.iter().any(|(i, _)| i == id)
    };
    assert!(l.iter().any(|s| has(s, "offline")) && l.iter().any(|s| !has(s, "offline")));
    // the app cannot set an environment key
    let set = src.replace(
        "login: \"list\" }",
        "login: { to: \"list\", set: { online: \"online\" } } }",
    );
    assert!(
        run_ex(&set)
            .iter()
            .any(|d| d.code == "SUI0123" && d.message.contains("online")),
        "{:?}",
        run_ex(&set)
    );
    // a scenario cannot invent a value or a key
    let bad_value = src.replace(
        "{ environment: { online: \"offline\" } }",
        "{ environment: { online: \"flaky\" } }",
    );
    assert!(
        run_ex(&bad_value)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("not a value")),
        "{:?}",
        run_ex(&bad_value)
    );
    let bad_key = src.replace(
        "{ environment: { online: \"offline\" } }",
        "{ environment: { wifi: \"off\" } }",
    );
    assert!(
        run_ex(&bad_key)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("not an environment key")),
        "{:?}",
        run_ex(&bad_key)
    );
}

#[test]
fn routes_have_bounded_titles_and_redirects_that_end_at_a_page() {
    // SUI-SPEC-M-ROUTE-EXTRAS
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/routed-shop.ts");
    let run_ex = |s: &str| check_source("routed-shop.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    let untitled = src.replace(", title: \"About us\"", "");
    assert!(
        run_ex(&untitled)
            .iter()
            .any(|d| d.code == "SUI0144" && d.message.contains("/about")),
        "{:?}",
        run_ex(&untitled)
    );
    let long = src.replace(
        "title: \"Shop tabs\"",
        &format!("title: \"{}\"", "x".repeat(61)),
    );
    assert!(run_ex(&long)
        .iter()
        .any(|d| d.code == "SUI0144" && d.message.contains("61")));
    let dangling = src.replace("redirect: \"/\"", "redirect: \"/gone\"");
    assert!(run_ex(&dangling)
        .iter()
        .any(|d| d.code == "SUI0141" && d.message.contains("/gone")));
    let looped = src.replace(
        "{ path: \"/home\", redirect: \"/\" },",
        "{ path: \"/home\", redirect: \"/old\" },\n    { path: \"/old\", redirect: \"/home\" },",
    );
    assert!(
        run_ex(&looped)
            .iter()
            .any(|d| d.code == "SUI0142" && d.message.contains("loops")),
        "{:?}",
        run_ex(&looped)
    );
}

#[test]
fn a_request_contract_is_complete_and_generates_msw_handlers() {
    // SUI-SPEC-M-MSW
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/todo-resource.ts");
    let run_ex = |s: &str| check_source("todo-resource.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // a missing outcome
    let missing = src.replace("        empty: { status: 200, body: { items: [] } },\n", "");
    assert!(
        run_ex(&missing)
            .iter()
            .any(|d| d.code == "SUI0145" && d.message.contains("`empty`")),
        "{:?}",
        run_ex(&missing)
    );
    // a status that does not fit
    let wrong = src.replace(
        "status: 200,
          body: { items: [\"Buy milk\"",
        "status: 500,
          body: { items: [\"Buy milk\"",
    );
    assert!(
        run_ex(&wrong).iter().any(|d| d.code == "SUI0146"),
        "{:?}",
        run_ex(&wrong)
    );
    // an outcome the resource does not have
    let extra = src.replace(
        "\"error.network\": { status: 503,",
        "\"error.gone\": { status: 410, body: {} },\n        \"error.network\": { status: 503,",
    );
    assert!(
        run_ex(&extra)
            .iter()
            .any(|d| d.code == "SUI0145" && d.message.contains("error.gone")),
        "{:?}",
        run_ex(&extra)
    );
    // bad method
    let method = src.replace("method: \"GET\"", "method: \"FETCH\"");
    assert!(run_ex(&method).iter().any(|d| d.code == "SUI0145"));
    // the generated module is deterministic and carries the contract
    let a = safeui_check::msw_module("todo-resource.ts", &src);
    assert_eq!(a, safeui_check::msw_module("todo-resource.ts", &src));
    assert!(a.contains("http.get(\"/api/todos\""), "{a}");
    assert!(
        a.contains("\"ok\": [200, {\"items\":[\"Buy milk\",\"Call Ann\",\"Pay rent\"]}]"),
        "{a}"
    );
    assert!(a.contains("\"error.unauthorized\": [401,"), "{a}");
    assert!(!a.contains("timeout"), "timeout has no answer");
}

#[test]
fn route_guards_are_run_over_the_values_they_read() {
    // SUI-SPEC-M-ROUTE-GUARD
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/routed-shop.ts");
    let run_ex = |s: &str| check_source("routed-shop.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // nobody can ever get in
    let never = src.replace("c.role === \"admin\"", "c.role === \"owner\"");
    assert!(
        run_ex(&never)
            .iter()
            .any(|d| d.code == "SUI0147" && d.message.contains("can never be shown")),
        "{:?}",
        run_ex(&never)
    );
    // a guard that guards nothing
    let always = src.replace("c.role === \"admin\"", "true");
    assert!(
        run_ex(&always).iter().any(|d| d.code == "SUI0149"),
        "{:?}",
        run_ex(&always)
    );
    // not a boolean
    let wild = src.replace("c.role === \"admin\"", "c.role");
    assert!(
        run_ex(&wild)
            .iter()
            .any(|d| d.code == "SUI0147" && d.message.contains("boolean")),
        "{:?}",
        run_ex(&wild)
    );
    // a redirect that goes nowhere, and back to itself
    let gone = src.replace("else: \"/login\"", "else: \"/gone\"");
    assert!(
        run_ex(&gone).iter().any(|d| d.code == "SUI0148"),
        "{:?}",
        run_ex(&gone)
    );
    let itself = src.replace("else: \"/login\"", "else: \"/admin\"");
    assert!(
        run_ex(&itself)
            .iter()
            .any(|d| d.code == "SUI0148" && d.message.contains("same route")),
        "{:?}",
        run_ex(&itself)
    );
    // a key that is not declared
    let undeclared = src.replace("reads: [\"role\"]", "reads: [\"clearance\"]");
    assert!(
        run_ex(&undeclared)
            .iter()
            .any(|d| d.code == "SUI0141" && d.message.contains("clearance")),
        "{:?}",
        run_ex(&undeclared)
    );
}

#[test]
fn nested_routes_share_their_guard_and_are_checked_as_a_flat_tree() {
    // SUI-SPEC-M-ROUTE-NEST
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/routed-shop.ts");
    let run_ex = |s: &str| check_source("routed-shop.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // the shared guard is checked for every child: one that nobody passes hides the whole tree
    let never = src.replace("c.role === \"admin\"", "c.role === \"owner\"");
    let d = run_ex(&never);
    assert!(
        d.iter().any(|x| x.message.contains("`/admin`"))
            && d.iter().any(|x| x.message.contains("`/admin/users`")),
        "{d:?}"
    );
    // a child path that collides with a literal sibling is an ambiguity like any other
    let clash = src.replace(
        "{ path: \"/users\", state: \"users\", title: \"Users\" },",
        "{ path: \"/:slug\", state: \"users\", title: \"Users\" },",
    );
    assert!(
        run_ex(&clash).iter().any(|x| x.code == "SUI0141"),
        "{:?}",
        run_ex(&clash)
    );
}

#[test]
fn a_state_over_the_node_budget_is_reported_with_its_cost() {
    // SUI-SPEC-M-BUDGET
    let mut rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/paged-table.ts");
    // the table has a list of 8 rows (3 nodes each), a title, an empty message and a button
    assert!(check_source("paged-table.ts", &src, &rules).is_empty());
    rules.max_nodes = Some(40);
    assert!(
        check_source("paged-table.ts", &src, &rules).is_empty(),
        "within the budget"
    );
    rules.max_nodes = Some(20);
    let d = check_source("paged-table.ts", &src, &rules);
    let f = d.iter().find(|x| x.code == "SUI0156").expect("SUI0156");
    assert!(
        f.message.contains("state `table` mounts")
            && f.message.contains("above rules.yaml `max_nodes` 20"),
        "{}",
        f.message
    );
}

#[test]
fn a_response_schema_is_validated_with_a_real_json_schema_implementation() {
    // SUI-SPEC-M-SCHEMA
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/screens/todo-resource.ts");
    let run_ex = |s: &str| check_source("todo-resource.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // the example breaks the contract it declares (a title longer than the 12 columns the screen has)
    let long = src.replace(
        "body: { items: [\"Buy milk\", \"Call Ann\", \"Pay rent\"] }",
        "body: { items: [\"Buy milk and a very long thing\", \"Call Ann\"] }",
    );
    let d = run_ex(&long);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0157" && x.message.contains("outcome `ok`")),
        "{d:?}"
    );
    // more rows than the list can show
    let many = src.replace(
        "body: { items: [\"Buy milk\", \"Call Ann\", \"Pay rent\"] }",
        "body: { items: [\"a\", \"b\", \"c\", \"d\", \"e\", \"f\"] }",
    );
    assert!(
        run_ex(&many).iter().any(|x| x.code == "SUI0157"),
        "{:?}",
        run_ex(&many)
    );
    // an invalid schema is reported, not ignored
    let invalid = src.replace(
        "type: \"object\",\n            required",
        "type: \"nonsense\",\n            required",
    );
    assert!(
        run_ex(&invalid)
            .iter()
            .any(|x| x.code == "SUI0157" && x.message.contains("invalid schema")),
        "{:?}",
        run_ex(&invalid)
    );
    // the validator itself: a draft 2020-12 keyword and sorted errors
    let e = safeui_check::schema::validate(
        r#"{"type":"object","required":["a","b"],"properties":{"n":{"type":"integer","minimum":3}}}"#,
        r#"{"n":1}"#,
    );
    assert_eq!(e.len(), 3, "{e:?}");
    assert!(e.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn the_showcase_app_uses_every_feature_and_passes_every_gate() {
    // SUI-SPEC-M-SHOWCASE
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/showcase.ts");
    let run = |r: &safeui_rules::Rules, s: &str| check_source("showcase.ts", s, r);
    assert!(run(&rules, &src).is_empty(), "{:?}", run(&rules, &src));
    // the same app at three more screen sizes and in a dark theme (its colours are tokens, so only the contrast is re-checked)
    let mut wide = rules.clone();
    wide.viewports = vec![
        safeui_rules::Viewport {
            width: 768,
            height: 1024,
        },
        safeui_rules::Viewport {
            width: 1280,
            height: 800,
        },
    ];
    assert!(run(&wide, &src).is_empty(), "{:?}", run(&wide, &src));
    // every area of the library is really in the file
    for needle in [
        "routes:",
        "redirect:",
        "guard:",
        "nest(",
        "notFound:",
        "resource(",
        "concurrency:",
        "request:",
        "schema:",
        "list(",
        "scroll:",
        "fn(",
        "t.derive",
        "input(",
        "select(",
        "toggle(",
        "environment:",
        "island(",
        "overflow:",
        "scenarios:",
        "t.text(",
        "t.int(",
        "t.choice(",
    ] {
        assert!(src.contains(needle), "the showcase does not use {needle}");
    }
    // 4 scenarios, an island in the trust report, a contract with four outcomes
    let report = safeui_check::trust_report("showcase.ts", &src);
    assert_eq!(report.len(), 1);
    let msw = safeui_check::msw_module("showcase.ts", &src);
    assert!(
        msw.contains("http.get(\"/api/products\"") && msw.contains("\"error.unauthorized\": [401,")
    );
    // a broken scenario, a missing failure rendering and a dead guard are each caught
    let bad_scenario = src.replace(
        "{ expect: { ctx: { items: \"2\" } } }",
        "{ expect: { ctx: { items: \"3\" } } }",
    );
    assert!(run(&rules, &bad_scenario)
        .iter()
        .any(|d| d.code == "SUI0140"));
    let no_auth_note = src
        .replace(
            "        note(\"err-auth\", \"Please sign in again\", \"catalog\", \"error.unauthorized\", \"danger\"),
",
            "",
        )
        .replace(
            "        only(\"catalog\", \"error.unauthorized\", button({ id: \"sign-in\", label: \"Sign in\", onPress: \"to-login\" })),
",
            "",
        );
    assert!(run(&rules, &no_auth_note)
        .iter()
        .any(|d| d.code == "SUI0134" || d.code == "SUI0136"));
    let dead_guard = src.replace("c.role === \"admin\"", "true");
    assert!(run(&rules, &dead_guard).iter().any(|d| d.code == "SUI0149"));
    // without the declared overflow policy the name (up to 16 characters after "Thanks, ") overflows its 22 columns
    let no_policy = src.replace(", overflow: \"ellipsis\"", "");
    assert!(run(&rules, &no_policy).iter().any(|d| d.code == "SUI0109"));
}

#[test]
fn a_design_tool_canvas_proves_shapes_stay_inside_for_every_value() {
    // SUI-SPEC-M-CANVAS
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/designer.ts");
    let run_ex = |s: &str| check_source("designer.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // an int that can be dragged or typed past the edge: proved from the range alone
    let wide = src.replace("[\"ax\", 0, 26, 2]", "[\"ax\", 0, 31, 2]");
    let d = run_ex(&wide);
    assert!(
        d.iter().any(|x| x.code == "SUI0160"
            && x.message.contains("shape-a")
            && x.message.contains("can leave")),
        "{d:?}"
    );
    assert!(
        d.iter()
            .any(|x| x.help.as_deref().unwrap_or("").contains("0..")),
        "the help names the range to declare"
    );
    // a resizable shape: its largest size counts too
    let tall = src.replace("[\"ah\", 2, 8, 7]", "[\"ah\", 2, 12, 7]");
    assert!(
        run_ex(&tall).iter().any(|x| x.code == "SUI0160"),
        "{:?}",
        run_ex(&tall)
    );
    // a fill that is not a palette token
    let colour = src.replace(
        "ca: t.choice({ value: \"primary\", options: [\"primary\", \"danger\", \"success\"] })",
        "ca: t.choice({ value: \"primary\", options: [\"primary\", \"hotpink\"] })",
    );
    assert!(
        run_ex(&colour)
            .iter()
            .any(|x| x.code == "SUI0161" && x.message.contains("hotpink")),
        "{:?}",
        run_ex(&colour)
    );
    // events the shapes send must be handled
    let dead = src.replace(
        "        moved: \"edit\",
",
        "",
    );
    assert!(
        run_ex(&dead)
            .iter()
            .any(|x| x.code == "SUI0107" && x.message.contains("moved")),
        "{:?}",
        run_ex(&dead)
    );
    // layout: the canvas window is a fixed box and the card sits where its derived pixels say
    let l = safeui_check::machine_layouts("designer.ts", &src, &rules);
    let st = l
        .iter()
        .find(|s| s.nodes.iter().any(|(i, _)| i == "shape-a"))
        .expect("a layout with the card");
    let get = |id: &str| st.nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!((get("canvas").w, get("canvas").h), (280.0, 260.0));
    let card = get("shape-a");
    assert_eq!((card.w, card.h), (100.0, 70.0));
    assert_eq!(
        (card.x - get("canvas").x, card.y - get("canvas").y),
        (20.0, 20.0)
    );
}

#[test]
fn a_whole_store_reducer_builds_undo_and_is_checked_over_its_domain() {
    // SUI-SPEC-M-UPDATE
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = r#"const step = fn((c: { x: number }, arg: string | null) => ({ prev: c.x, x: Math.min(9, c.x + 1) }));
const undo = fn((c: { x: number; prev: number }) => ({ x: c.prev, prev: c.x }));
machine({ id: "m", initial: "a",
  context: { x: t.int({ value: 0, min: 0, max: 9 }), prev: t.int({ value: 0, min: 0, max: 9 }) },
  scenarios: [{ name: "undo goes back, undo again redoes", steps: [
    { press: "step" }, { press: "step" }, { press: "step" },
    { expect: { ctx: { x: "3", prev: "2" } } },
    { press: "undo" },
    { expect: { ctx: { x: "2", prev: "3" } } },
    { press: "undo" },
    { expect: { ctx: { x: "3", prev: "2" } } },
  ] }],
  states: { a: {
    view: stack({ id: "root", gap: space(1), children: [
      text({ id: "t", content: ["x=", val({ key: "x" })], cols: 6 }),
      button({ id: "s", label: "Step", onPress: "step" }), button({ id: "u", label: "Undo", onPress: "undo" }) ] }),
    on: {
      step: { to: "a", update: { reads: ["x"], writes: ["x", "prev"], fn: step } },
      undo: { to: "a", update: { reads: ["x", "prev"], writes: ["x", "prev"], fn: undo } },
    } } } });"#;
    let d = check_source("m.ts", src, &rules);
    assert!(d.is_empty(), "{d:?}");
    // a key the reducer did not declare, a value outside the range, an undeclared key, a computed key
    let sneaky = src.replace(
        "({ prev: c.x, x: Math.min(9, c.x + 1) })",
        "({ prev: c.x, x: Math.min(9, c.x + 1), z: 1 })",
    );
    assert!(check_source("m.ts", &sneaky, &rules)
        .iter()
        .any(|x| x.code == "SUI0131" && x.message.contains("not in `writes`")));
    let wild = src.replace("Math.min(9, c.x + 1)", "c.x + 1");
    let d = check_source("m.ts", &wild, &rules);
    assert!(
        d.iter()
            .any(|x| x.code == "SUI0131" && x.message.contains("outside 0..9")),
        "{d:?}"
    );
    let undeclared = src.replace(
        "writes: [\"x\", \"prev\"], fn: step",
        "writes: [\"x\", \"prev\", \"ghost\"], fn: step",
    );
    assert!(check_source("m.ts", &undeclared, &rules)
        .iter()
        .any(|x| x.code == "SUI0123" && x.message.contains("ghost")));
    // the scenario really runs the reducer: a wrong expectation names the step
    let off = src.replace("{ x: \"2\", prev: \"3\" }", "{ x: \"3\", prev: \"3\" }");
    assert!(check_source("m.ts", &off, &rules)
        .iter()
        .any(|x| x.code == "SUI0140"));
    // a big domain is sampled and says so
    let big = src
        .replace("max: 9 }), prev", "max: 9000 }), prev")
        .replace("Math.min(9, c.x + 1)", "Math.min(9000, c.x + 1)");
    let big = big.replace(
        "prev: t.int({ value: 0, min: 0, max: 9 })",
        "prev: t.int({ value: 0, min: 0, max: 9000 })",
    );
    assert!(
        check_source("m.ts", &big, &rules)
            .iter()
            .any(|x| x.code == "SUI0132"),
        "{:?}",
        check_source("m.ts", &big, &rules)
    );
}

#[test]
fn a_derived_int_has_a_proven_range_and_moves_shapes() {
    // SUI-SPEC-M-DERIVED-INT
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = r#"const place = fn((c: { ax: number; zoom: string }) => Math.floor((c.ax * (c.zoom === "200" ? 200 : c.zoom === "100" ? 100 : 50)) / 100));
machine({ id: "m", initial: "a",
  context: { ax: t.int({ value: 20, min: 0, max: 30 }), zoom: t.choice({ value: "200", options: ["50", "100", "200"] }) },
  derived: { sx: t.derive({ from: ["ax", "zoom"], min: 0, max: 60, fn: place }) },
  states: { a: {
    view: stack({ id: "root", gap: space(1), children: [
      canvas({ id: "cv", width: 100, height: 60, children: [shape({ id: "s", x: { key: "sx" }, y: 10, w: 40, h: 20, fill: "primary" })] }),
      button({ id: "z", label: "Zoom", onPress: "z" })] }),
    on: { z: { to: "a", set: { zoom: "50" } } } } } });"#;
    let d = check_source("m.ts", src, &rules);
    assert!(d.is_empty(), "{d:?}");
    // the layout starts where the function says: 20 * 200 / 100 = 40
    let l = safeui_check::machine_layouts("m.ts", src, &rules);
    let get = |id: &str| l[0].nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(get("s").x - get("cv").x, 40.0);
    // the function leaves the range it declared
    let wild = src.replace("min: 0, max: 60, fn", "min: 0, max: 30, fn");
    assert!(check_source("m.ts", &wild, &rules)
        .iter()
        .any(|x| x.code == "SUI0131" && x.message.contains("outside the declared range")));
    // the declared range is what the canvas proof uses: 0..80 plus a 40 wide shape leaves a 100 wide canvas
    let loose = src.replace("min: 0, max: 60, fn", "min: 0, max: 80, fn");
    assert!(
        check_source("m.ts", &loose, &rules)
            .iter()
            .any(|x| x.code == "SUI0160"),
        "{:?}",
        check_source("m.ts", &loose, &rules)
    );
    // nothing can set it
    let set = src.replace("set: { zoom: \"50\" }", "set: { sx: 5 }");
    assert!(check_source("m.ts", &set, &rules)
        .iter()
        .any(|x| x.code == "SUI0123" && x.message.contains("sx")));
}

#[test]
fn keyboard_shortcuts_are_normalised_checked_and_scriptable() {
    // SUI-SPEC-M-KEYS
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let view = |extra: &str, keys: &str| {
        format!(
            "machine({{ id: \"m\", initial: \"a\", context: {{ n: t.int({{ value: 0, min: 0, max: 5 }}) }}, scenarios: [{{ name: \"keys\", steps: [{{ key: \"Ctrl+Z\" }}, {{ expect: {{ ctx: {{ n: \"1\" }} }} }}] }}], states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [button({{ id: \"b\", label: \"Go\", onPress: \"go\" }}){extra}] }}), keys: {{ {keys} }}, on: {{ go: \"a\", undo: {{ to: \"a\", set: {{ n: \"+1\" }} }} }} }} }} }});"
        )
    };
    let ok = view("", "\"ctrl+z\": \"undo\", Delete: \"go\"");
    assert!(
        check_source("m.ts", &ok, &rules).is_empty(),
        "{:?}",
        check_source("m.ts", &ok, &rules)
    );
    // not a chord
    let bad = view("", "\"ctrl+zz\": \"undo\"");
    assert!(check_source("m.ts", &bad, &rules)
        .iter()
        .any(|d| d.code == "SUI0163" && d.message.contains("not a key")));
    let bad_mod = view("", "\"super+z\": \"undo\"");
    assert!(check_source("m.ts", &bad_mod, &rules)
        .iter()
        .any(|d| d.code == "SUI0163" && d.message.contains("not a modifier")));
    // a bare letter while an input is on screen would fire while typing
    let typing = view(
        ", input({ id: \"i\", label: \"Name\", bind: \"k\", onInput: \"go\" })",
        "\"d\": \"go\", \"ctrl+z\": \"undo\"",
    )
    .replace("context: {", "context: { k: \"\",");
    assert!(
        check_source("m.ts", &typing, &rules)
            .iter()
            .any(|d| d.code == "SUI0163" && d.message.contains("while the user types")),
        "{:?}",
        check_source("m.ts", &typing, &rules)
    );
    // an event the state does not handle
    let dead = view("", "\"ctrl+z\": \"undo\", \"ctrl+y\": \"redo\"");
    assert!(check_source("m.ts", &dead, &rules)
        .iter()
        .any(|d| d.code == "SUI0164" && d.message.contains("redo")));
    // two spellings of one chord
    let dup = view("", "\"ctrl+z\": \"undo\", \"Z+ctrl\": \"go\"");
    assert!(
        check_source("m.ts", &dup, &rules)
            .iter()
            .any(|d| d.code == "SUI0105" || d.code == "SUI0163"),
        "{:?}",
        check_source("m.ts", &dup, &rules)
    );
    // the scenario presses an unbound chord
    let unbound = ok.replace("key: \"Ctrl+Z\"", "key: \"ctrl+q\"");
    assert!(check_source("m.ts", &unbound, &rules)
        .iter()
        .any(|d| d.code == "SUI0140" && d.message.contains("no shortcut")));
}

#[test]
fn unknown_properties_are_reported_with_a_suggestion() {
    // SUI-SPEC-M-PROPS
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = |props: &str| {
        format!("machine({{ id: \"m\", initial: \"a\", states: {{ a: {{ view: stack({{ id: \"root\", gap: space(1), children: [button({{ id: \"b\", label: \"Go\", onPress: \"go\"{props} }})] }}), on: {{ go: \"a\" }} }} }} }});")
    };
    assert!(check_source("m.ts", &src(", size: \"compact\""), &rules).is_empty());
    let d = check_source("m.ts", &src(", compact: true"), &rules);
    assert!(
        d.iter().any(
            |x| x.message.contains("`compact` is not a property of button")
                && x.message.contains("did you mean `size`")
        ),
        "{d:?}"
    );
    let typo = check_source("m.ts", &src(", onPres: \"go\""), &rules);
    assert!(
        typo.iter()
            .any(|x| x.message.contains("did you mean `onPress`")),
        "{typo:?}"
    );
    // the lists are generated from the TypeScript types: every property of every view type is accepted
    let ts = include_str!("../../../packages/ui/src/view.ts");
    for (kind, allowed) in safeui_check::model::ALLOWED_PROPS {
        for p in *allowed {
            assert!(
                ts.contains(&format!("readonly {p}")),
                "{kind}: `{p}` is not in view.ts"
            );
        }
    }
}

#[test]
fn a_canvas_can_zoom_nest_and_repeat_and_still_proves_every_shape_inside() {
    // SUI-SPEC-M-CANVAS-VIEW
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/designer.ts");
    let run_ex = |s: &str| check_source("designer.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // the proof is against the content (400 wide), however it is zoomed: a wider range leaves it
    let wide = src.replace("[\"ax\", 0, 26, 2]", "[\"ax\", 0, 31, 2]");
    assert!(
        run_ex(&wide)
            .iter()
            .any(|x| x.code == "SUI0160" && x.message.contains("shape-a")),
        "{:?}",
        run_ex(&wide)
    );
    // a group's children must fit the group's smallest size
    let child = src.replace("x: 40, y: 16, w: 12, h: 12", "x: 56, y: 16, w: 12, h: 12");
    assert!(
        run_ex(&child)
            .iter()
            .any(|x| x.code == "SUI0160" && x.message.contains("badge-dot")),
        "{:?}",
        run_ex(&child)
    );
    // zoom must be a percentage int, pan must stay in the content
    let bad_zoom = src.replace(
        "zoom: t.int({ value: 100, min: 25, max: 200 })",
        "zoom: t.int({ value: 100, min: 0, max: 200 })",
    );
    assert!(
        run_ex(&bad_zoom).iter().any(|x| x.code == "SUI0165"),
        "{:?}",
        run_ex(&bad_zoom)
    );
    let bad_pan = src.replace(
        "panx: t.int({ value: 0, min: 0, max: CW })",
        "panx: t.int({ value: 0, min: 0, max: 900 })",
    );
    assert!(
        run_ex(&bad_pan).iter().any(|x| x.code == "SUI0165"),
        "{:?}",
        run_ex(&bad_pan)
    );
    // dragging something that is computed (or not an int) is refused
    let drag_derived = src.replace(
        "draggable: { x: \"aw\", y: \"ah\", unit: G }",
        "draggable: { x: \"hx\", y: \"hy\", unit: G }",
    );
    assert!(
        run_ex(&drag_derived)
            .iter()
            .any(|x| x.code == "SUI0160" && x.message.contains("hx")),
        "{:?}",
        run_ex(&drag_derived)
    );
    // `each` makes a dynamic number of shapes: its count must fit the maximum
    let many = src.replace(
        "stars: t.int({ value: 2, min: 0, max: 4 })",
        "stars: t.int({ value: 2, min: 0, max: 9 })",
    );
    assert!(
        run_ex(&many).iter().any(|x| x.code == "SUI0138"),
        "{:?}",
        run_ex(&many)
    );
    // the layout starts at the initial zoom and pan: the card is where its derived pixels say
    let l = safeui_check::machine_layouts("designer.ts", &src, &rules);
    let st = l
        .iter()
        .find(|s| s.nodes.iter().any(|(i, _)| i == "shape-a"))
        .expect("a layout with the card");
    let get = |id: &str| st.nodes.iter().find(|(i, _)| i == id).unwrap().1;
    assert_eq!(
        (
            get("shape-a").x - get("canvas").x,
            get("shape-a").y - get("canvas").y
        ),
        (20.0, 20.0)
    );
}

#[test]
fn persisted_keys_are_declared_migrated_and_held_to_their_domains() {
    // SUI-SPEC-M-STORAGE
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/designer.ts");
    let run_ex = |s: &str| check_source("designer.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // a version bump without a migration loses the users' saved work
    let bump = src.replace("version: 2,", "version: 3,");
    assert!(
        run_ex(&bump)
            .iter()
            .any(|d| d.code == "SUI0167" && d.message.contains("version 2")),
        "{:?}",
        run_ex(&bump)
    );
    // unless older data is discarded on purpose
    let discard = bump.replace("version: 3,", "version: 3, discardOlder: true,");
    assert!(
        !run_ex(&discard)
            .iter()
            .any(|d| d.code == "SUI0167" && d.message.contains("nothing migrates")),
        "{:?}",
        run_ex(&discard)
    );
    // a migration that returns a value outside the declared range, run on the recorded sample
    let wild = src.replace(
        "Math.max(25, Math.min(200, Math.round(old.zoom * 100)))",
        "Math.round(old.zoom * 1000)",
    );
    assert!(
        run_ex(&wild)
            .iter()
            .any(|d| d.code == "SUI0131" && d.message.contains("zoom")),
        "{:?}",
        run_ex(&wild)
    );
    // a migration with no recorded data cannot be verified
    let blind = src.replace(
        "samples: [{ zoom: 1.5, ttl: \"Old\" }, { zoom: 0.5 }, { ttl: \"Only a title\" }]",
        "samples: []",
    );
    assert!(
        run_ex(&blind)
            .iter()
            .any(|d| d.code == "SUI0167" && d.message.contains("no samples")),
        "{:?}",
        run_ex(&blind)
    );
    // computed and undeclared keys cannot be persisted
    let derived = src.replace("\"zoom\", \"stars\"", "\"zoom\", \"hx\", \"stars\"");
    assert!(
        run_ex(&derived)
            .iter()
            .any(|d| d.code == "SUI0166" && d.message.contains("hx")),
        "{:?}",
        run_ex(&derived)
    );
    let ghost = src.replace("\"zoom\", \"stars\"", "\"zoom\", \"ghost\", \"stars\"");
    assert!(
        run_ex(&ghost)
            .iter()
            .any(|d| d.code == "SUI0166" && d.message.contains("ghost")),
        "{:?}",
        run_ex(&ghost)
    );
    // the status key must be an ok/failed choice
    let status = src.replace(
        "saved: t.choice({ value: \"ok\", options: [\"ok\", \"failed\"] }),",
        "saved: \"\",",
    );
    assert!(
        run_ex(&status)
            .iter()
            .any(|d| d.code == "SUI0166" && d.message.contains("status")),
        "{:?}",
        run_ex(&status)
    );
    // the scenario is real: a wrong expectation about what survives is named
    let off = src.replace("{ expect: { ctx: { bx: \"22\", zoom: \"125\", stars: \"3\", selected: \"none\", saved: \"ok\" } } }", "{ expect: { ctx: { bx: \"20\" } } }");
    assert!(
        run_ex(&off)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("survives a reload")),
        "{:?}",
        run_ex(&off)
    );
}

#[test]
fn a_socket_is_rendered_in_every_state_bounded_and_its_messages_are_verified() {
    // SUI-SPEC-M-SOCKET
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/room.ts");
    let run_ex = |s: &str| check_source("room.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // a screen that shows the connection must render every state of it
    let no_reconnecting = src.replace(
        "is: \"equals\", value: \"reconnecting\" } }),",
        "is: \"equals\", value: \"idle\" } }),",
    );
    assert!(
        run_ex(&no_reconnecting)
            .iter()
            .any(|d| d.code == "SUI0170" && d.message.contains("reconnecting")),
        "{:?}",
        run_ex(&no_reconnecting)
    );
    // reconnection must be bounded
    let endless = src.replace("retry: { max: 2 },", "retry: { max: 50 },");
    assert!(
        run_ex(&endless).iter().any(|d| d.code == "SUI0172"),
        "{:?}",
        run_ex(&endless)
    );
    // something must connect it
    let idle = src.replace("on: { join: \"live\" },", "on: {},");
    assert!(
        run_ex(&idle).iter().any(|d| d.code == "SUI0171"),
        "{:?}",
        run_ex(&idle)
    );
    // a reducer that can leave the declared range, found on the payload that does it
    let wild = src.replace("({ price: n, trend:", "({ price: n + 1, trend:");
    assert!(
        run_ex(&wild)
            .iter()
            .any(|d| d.code == "SUI0131" && d.message.contains("price")),
        "{:?}",
        run_ex(&wild)
    );
    // the connection state belongs to the environment: neither a transition nor a message may write it
    let writes = src.replace("writes: [\"online\"],", "writes: [\"feed\"],");
    assert!(
        run_ex(&writes)
            .iter()
            .any(|d| d.code == "SUI0123" && d.message.contains("feed")),
        "{:?}",
        run_ex(&writes)
    );
    let sets = src.replace(
        "on: { join: \"live\" },",
        "on: { join: { to: \"live\", set: { feed: \"open\" } } },",
    );
    assert!(
        run_ex(&sets)
            .iter()
            .any(|d| d.code == "SUI0123" && d.message.contains("feed")),
        "{:?}",
        run_ex(&sets)
    );
    // a message that arrives while the connection is not open is a protocol error
    let early = src.replace(
        "{ socket: \"feed\", as: \"open\" },\n        { message: \"feed.presence\", with: 3 },",
        "{ message: \"feed.presence\", with: 3 },\n        { socket: \"feed\", as: \"open\" },",
    );
    assert!(
        run_ex(&early)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("protocol error")),
        "{:?}",
        run_ex(&early)
    );
    // a payload outside what the kind declares is rejected
    let big = src.replace("with: 3 }", "with: 30 }");
    assert!(
        run_ex(&big)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("rejected")),
        "{:?}",
        run_ex(&big)
    );
    // giving up is real: one drop fewer and the socket is still trying
    let hopeful = src.replace(
        "{ socket: \"feed\", as: \"drop\" },\n        { socket: \"feed\", as: \"drop\" },\n        { socket: \"feed\", as: \"drop\" },\n        { expect: { ctx: { feed: \"failed\" }",
        "{ socket: \"feed\", as: \"drop\" },\n        { socket: \"feed\", as: \"drop\" },\n        { expect: { ctx: { feed: \"failed\" }",
    );
    assert!(
        run_ex(&hopeful)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("but it is `reconnecting`")),
        "{:?}",
        run_ex(&hopeful)
    );
}

#[test]
fn focus_and_clipboard_commands_name_things_that_exist_and_are_visible() {
    // SUI-SPEC-M-COMMANDS
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/designer.ts");
    let run_ex = |s: &str| check_source("designer.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // focusing something that is not there
    let ghost = src.replace("focus: \"in-ttl\"", "focus: \"in-nothing\"");
    assert!(
        run_ex(&ghost)
            .iter()
            .any(|d| d.code == "SUI0173" && d.message.contains("in-nothing")),
        "{:?}",
        run_ex(&ghost)
    );
    // or something that cannot take focus
    let text = src.replace("focus: \"in-ttl\"", "focus: \"title\"");
    assert!(
        run_ex(&text)
            .iter()
            .any(|d| d.code == "SUI0173" && d.message.contains("not something")),
        "{:?}",
        run_ex(&text)
    );
    // copying a key nobody declared
    let key = src.replace("copy: \"ttl\"", "copy: \"nope\"");
    assert!(
        run_ex(&key).iter().any(|d| d.code == "SUI0174"),
        "{:?}",
        run_ex(&key)
    );
    // the field is only shown when the title is selected: focusing it without selecting it is caught by the scenario
    let hidden = src.replace(
        "set: { selected: \"c\" }, focus: \"in-ttl\"",
        "set: { selected: \"a\" }, focus: \"in-ttl\"",
    );
    assert!(
        run_ex(&hidden)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("hidden")),
        "{:?}",
        run_ex(&hidden)
    );
    // a wrong expectation about the clipboard is named
    let wrong = src.replace(
        "{ expect: { copied: \"Hello\" } }",
        "{ expect: { copied: \"Bye\" } }",
    );
    assert!(
        run_ex(&wrong)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("clipboard")),
        "{:?}",
        run_ex(&wrong)
    );
}

#[test]
fn reordering_rows_keeps_a_permutation_and_is_proved_over_every_drop() {
    // SUI-SPEC-M-REORDER
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/tasks.ts");
    let run_ex = |s: &str| check_source("tasks.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // a reducer that puts two rows in one slot is caught, whatever it was meant to do
    let dup = src.replace(
        "on: { ...rows.on },",
        "on: { \"tasks-grab\": rows.on[\"tasks-grab\"], \"tasks-moved\": { to: \"list\", update: { ...rows.on[\"tasks-moved\"].update, fn: fn((c) => ({ \"tasks-0\": 0, \"tasks-1\": 0, \"tasks-2\": 1 })) } } },",
    );
    assert!(
        run_ex(&dup)
            .iter()
            .any(|d| d.code == "SUI0131" && d.message.contains("all different")),
        "{:?}",
        run_ex(&dup)
    );
    // dropping a row where it was changes nothing; a wrong expectation about the new order is named
    let wrong = src.replace(
        "{ expect: { ctx: { \"tasks-0\": \"2\", \"tasks-1\": \"0\", \"tasks-2\": \"1\" } } }",
        "{ expect: { ctx: { \"tasks-0\": \"2\", \"tasks-1\": \"1\", \"tasks-2\": \"0\" } } }",
    );
    assert!(
        run_ex(&wrong).iter().any(|d| d.code == "SUI0140"),
        "{:?}",
        run_ex(&wrong)
    );
    // typing into something the user cannot edit
    let derived = src.replace(
        "{ input: { \"tasks-0\": \"2\" } },",
        "{ input: { \"tasks-y0\": \"2\" } },",
    );
    assert!(
        run_ex(&derived)
            .iter()
            .any(|d| d.code == "SUI0140" && d.message.contains("not a key the user can edit")),
        "{:?}",
        run_ex(&derived)
    );
}

#[test]
fn a_file_pick_is_judged_by_its_declaration_and_every_outcome_is_rendered() {
    // SUI-SPEC-M-FILE
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/avatar.ts");
    let run_ex = |s: &str| check_source("avatar.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // a screen that says nothing about a rejected size
    let silent = src.replace("value: \"rejected.size\" } }),", "value: \"idle\" } }),");
    assert!(
        run_ex(&silent)
            .iter()
            .any(|d| d.code == "SUI0175" && d.message.contains("rejected.size")),
        "{:?}",
        run_ex(&silent)
    );
    // no size limit, or accepting a nonsense type
    let no_max = src.replace(", maxKb: 512", "");
    assert!(
        run_ex(&no_max)
            .iter()
            .any(|d| d.code == "SUI0176" && d.message.contains("maxKb")),
        "{:?}",
        run_ex(&no_max)
    );
    let any = src.replace("accept: [\"image/png\", \"image/jpeg\"]", "accept: [\"*\"]");
    assert!(
        run_ex(&any)
            .iter()
            .any(|d| d.code == "SUI0176" && d.message.contains("media types")),
        "{:?}",
        run_ex(&any)
    );
    // nothing opens the picker
    let idle = src.replace("on: { choose: \"profile\", save:", "on: { save:");
    assert!(
        run_ex(&idle)
            .iter()
            .any(|d| d.code == "SUI0176" && d.message.contains("no state handles")),
        "{:?}",
        run_ex(&idle)
    );
    // the app may not decide the outcome itself
    let sets = src.replace(
        "save: { to: \"profile\", set: { saved: \"yes\" } }",
        "save: { to: \"profile\", set: { photo: \"ready\" } }",
    );
    assert!(
        run_ex(&sets)
            .iter()
            .any(|d| d.code == "SUI0123" && d.message.contains("photo")),
        "{:?}",
        run_ex(&sets)
    );
    // the limit is exact: 513 kB is too big (the scenario says so), and a wrong expectation is named
    let off = src.replace("kb: 513", "kb: 512");
    assert!(
        run_ex(&off).iter().any(|d| d.code == "SUI0140"),
        "{:?}",
        run_ex(&off)
    );
}

#[test]
fn every_language_is_complete_and_fits_its_text_box() {
    // SUI-SPEC-M-I18N
    let rules = safeui_rules::parse(&read("examples/rules.yaml")).unwrap();
    let src = read("examples/apps3/greeter.ts");
    let run_ex = |s: &str| check_source("greeter.ts", s, &rules);
    assert!(run_ex(&src).is_empty(), "{:?}", run_ex(&src));
    // a message missing in one language is named, with the language
    let missing = src.replace(", language: \"言語\"", "");
    let d = run_ex(&missing);
    assert!(
        d.iter().any(|d| d.code == "SUI0130"
            && d.message.contains("\"language\"")
            && d.message.contains("\"ja\"")),
        "{d:?}"
    );
    // placeholders must agree between languages
    let skew = src.replace("hello: \"Hallo, {name}!\"", "hello: \"Hallo, {who}!\"");
    let d = run_ex(&skew);
    assert!(
        d.iter()
            .any(|d| d.code == "SUI0130" && d.message.contains("placeholders")),
        "{d:?}"
    );
    // the widest language decides whether the text fits
    let narrow = src.replace("cols: 33", "cols: 20");
    let d = run_ex(&narrow);
    assert!(
        d.iter()
            .any(|d| d.code == "SUI0109" && d.message.contains("`hello`")),
        "{d:?}"
    );
    // a language the select offers but the catalog lacks cannot be chosen
    let ghost = src.replace(
        "options: [\"en\", \"ja\", \"de\"]",
        "options: [\"en\", \"ja\", \"de\", \"fr\"]",
    );
    assert!(
        !run_ex(&ghost).is_empty(),
        "a language without a catalog must be reported"
    );
}
