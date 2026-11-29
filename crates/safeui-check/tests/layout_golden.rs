//! Exact-number tests for the layout model. Added after mutation testing showed that changing
//! the layout arithmetic (offsets, placement, alignment, overlap edges) was not caught by the
//! behavioural tests; the browser oracle covers these numbers but is not part of `cargo test`.

use safeui_check::machine_check::{Rect, StateLayout};
use safeui_check::{check_source, machine_layouts};
use safeui_diag::Diagnostic;

fn rules() -> safeui_rules::Rules {
    safeui_rules::parse(
        "version: 1\npalette: []\nspace_steps: [0, 1, 2, 4]\nforbidden_apis: []\nforbidden_props: []\n",
    )
    .unwrap()
}

fn wrap(view: &str) -> String {
    format!(
        "machine({{ id: \"m\", initial: \"a\", states: {{ a: {{ view: {view}, on: {{ x: \"a\" }} }} }} }});"
    )
}

fn layout(view: &str) -> StateLayout {
    machine_layouts("m.ts", &wrap(view), &rules()).remove(0)
}

fn rect(l: &StateLayout, id: &str) -> Rect {
    l.nodes
        .iter()
        .find(|(i, _)| i == id)
        .unwrap_or_else(|| panic!("no node {id}"))
        .1
}

fn xywh(r: Rect) -> (f64, f64, f64, f64) {
    (r.x, r.y, r.w, r.h)
}

fn diags(view: &str) -> Vec<Diagnostic> {
    check_source("m.ts", &wrap(view), &rules())
}

fn has(d: &[Diagnostic], code: &str) -> bool {
    d.iter().any(|x| x.code == code)
}

fn layer(place: &str, extra: &str) -> String {
    format!("layer({{ id: \"l\", layer: \"toast\", place: \"{place}\", {extra} children: [] }})")
}

#[test]
fn layers_are_placed_with_a_16px_margin_in_a_360x640_viewport() {
    // SUI-SPEC-M-LAYOUT
    let expect = [
        ("top-start", (16.0, 16.0)),
        ("top-end", (244.0, 16.0)),
        ("bottom-start", (16.0, 574.0)),
        ("bottom-end", (244.0, 574.0)),
        ("center", (130.0, 295.0)),
    ];
    for (place, (x, y)) in expect {
        let view = format!(
            "stack({{ id: \"root\", gap: space(0), children: [{}] }})",
            layer(place, "width: 100, height: 50,")
        );
        let l = layout(&view);
        assert_eq!(xywh(rect(&l, "l")), (x, y, 100.0, 50.0), "{place}");
    }
}

#[test]
fn stack_alignment_positions_children_inside_the_padded_width() {
    // SUI-SPEC-M-ALIGN, SUI-SPEC-M-PADDING
    // text "aaaa" = 32 wide, button "Go" = 48 wide; padding space(2) = 8.
    let view = |align: &str, pad: &str| {
        format!(
            "stack({{ id: \"s\", gap: space(0), {pad} align: \"{align}\", children: [text({{ id: \"t\", content: \"aaaa\" }}), button({{ id: \"b\", label: \"Go\", onPress: \"x\" }})] }})"
        )
    };
    for (align, tx) in [("start", 0.0), ("center", 8.0), ("end", 16.0)] {
        let l = layout(&view(align, ""));
        assert_eq!(rect(&l, "t").x, tx, "{align}");
        assert_eq!(rect(&l, "b").x, 0.0);
        assert_eq!(rect(&l, "s").w, 48.0);
    }
    let l = layout(&view("center", "padding: space(2),"));
    assert_eq!(xywh(rect(&l, "s")), (0.0, 0.0, 64.0, 76.0));
    assert_eq!(xywh(rect(&l, "t")), (16.0, 8.0, 32.0, 20.0));
    assert_eq!(xywh(rect(&l, "b")), (8.0, 28.0, 48.0, 40.0));
}

#[test]
fn row_alignment_positions_children_inside_the_padded_height() {
    // SUI-SPEC-M-ALIGN, SUI-SPEC-M-PADDING
    // text is 20 high, button 40 high, gap space(1) = 4.
    let view = |align: &str, pad: &str| {
        format!(
            "row({{ id: \"r\", gap: space(1), {pad} align: \"{align}\", children: [text({{ id: \"t\", content: \"ab\" }}), button({{ id: \"b\", label: \"Go\", onPress: \"x\" }})] }})"
        )
    };
    for (align, ty) in [("start", 0.0), ("center", 10.0), ("end", 20.0)] {
        let l = layout(&view(align, ""));
        assert_eq!(rect(&l, "t").y, ty, "{align}");
        assert_eq!(xywh(rect(&l, "b")), (20.0, 0.0, 48.0, 40.0));
        assert_eq!(xywh(rect(&l, "r")), (0.0, 0.0, 68.0, 40.0));
    }
    let l = layout(&view("center", "padding: space(2),"));
    assert_eq!(xywh(rect(&l, "r")), (0.0, 0.0, 84.0, 56.0));
    assert_eq!(xywh(rect(&l, "t")), (8.0, 18.0, 16.0, 20.0));
    assert_eq!(xywh(rect(&l, "b")), (28.0, 8.0, 48.0, 40.0));
}

#[test]
fn layer_children_flow_in_a_column_inside_padding_and_gap() {
    // SUI-SPEC-M-LAYER-BOX
    let view = "stack({ id: \"root\", gap: space(0), children: [layer({ id: \"l\", layer: \"toast\", place: \"top-start\", padding: space(2), gap: space(1), children: [text({ id: \"t\", content: \"ab\" }), button({ id: \"b\", label: \"Go\", onPress: \"x\" })] })] })";
    let l = layout(view);
    // content = 48 wide (button) / 20 + 4 + 40 high, plus 8px padding on each side.
    assert_eq!(xywh(rect(&l, "l")), (16.0, 16.0, 64.0, 80.0));
    assert_eq!(xywh(rect(&l, "t")), (24.0, 24.0, 16.0, 20.0));
    assert_eq!(xywh(rect(&l, "b")), (24.0, 48.0, 48.0, 40.0));
    assert_eq!(l.parents.get("t").map(String::as_str), Some("l"));
    assert_eq!(l.parents.get("l").map(String::as_str), Some("root"));
    assert!(!l.parents.contains_key("root"));
}

#[test]
fn overlap_is_strict_touching_edges_do_not_cover() {
    // SUI-SPEC-M-OCCLUSION
    // A top-start layer occupies x 16..112, y 16..40. A 2-char text is 16 wide (touches x=16).
    let covered = |content: &str| {
        let view = format!(
            "stack({{ id: \"root\", gap: space(0), children: [text({{ id: \"t\", content: \"{content}\" }}), {}] }})",
            layer("top-start", "width: 96, height: 24,")
        );
        has(&diags(&view), "SUI0100")
    };
    assert!(
        !covered("aa"),
        "16px wide text only touches the layer's left edge"
    );
    assert!(covered("aaa"), "24px wide text overlaps it");
    // Right edge: a row puts the second text at x = 96 + 4; layer ends at x = 112.
    let right = |gap_text: &str| {
        let view = format!(
            "stack({{ id: \"root\", gap: space(0), children: [row({{ id: \"r\", gap: space(0), children: [text({{ id: \"pad\", content: \"{gap_text}\" }})] }}), {}] }})",
            layer("top-start", "width: 96, height: 24, mayCover: [\"r\"],")
        );
        has(&diags(&view), "SUI0100")
    };
    // 14 chars = 112 wide: the text ends exactly where the layer ends -> still overlaps the layer body.
    assert!(right(&"a".repeat(14)));
    // Vertical edge: second text starts at y = 20 + gap 4 = 24 where a 8px tall layer ends.
    let below = |h: u32| {
        let view = format!(
            "stack({{ id: \"root\", gap: space(1), children: [text({{ id: \"first\", content: \"aaaa\" }}), text({{ id: \"second\", content: \"aaaa\" }}), {}] }})",
            layer("top-start", &format!("width: 96, height: {h}, mayCover: [\"first\"],"))
        );
        has(&diags(&view), "SUI0100")
    };
    assert!(
        !below(8),
        "layer ends at y=24, exactly where `second` starts"
    );
    assert!(below(9), "one pixel further overlaps");
}

#[test]
fn layers_must_fit_the_viewport_exactly() {
    // SUI-SPEC-M-OCCLUSION
    let fits = |place: &str, size: &str| {
        let view = format!(
            "stack({{ id: \"root\", gap: space(0), children: [{}] }})",
            layer(place, size)
        );
        !has(&diags(&view), "SUI0106")
    };
    assert!(fits("top-start", "width: 344, height: 50,"));
    assert!(
        !fits("top-start", "width: 345, height: 50,"),
        "right edge 361 > 360"
    );
    assert!(fits("top-end", "width: 344, height: 50,"));
    assert!(!fits("top-end", "width: 345, height: 50,"), "left edge -1");
    assert!(fits("top-start", "width: 50, height: 624,"));
    assert!(
        !fits("top-start", "width: 50, height: 625,"),
        "bottom edge 641 > 640"
    );
    assert!(fits("bottom-start", "width: 50, height: 624,"));
    assert!(
        !fits("bottom-start", "width: 50, height: 625,"),
        "top edge -1"
    );
}

#[test]
fn explicit_layer_size_must_cover_the_content_exactly() {
    // SUI-SPEC-M-LAYER-BOX
    // content: text "abcd" = 32 wide, 20 high, no padding.
    let make = |size: &str| {
        let view = format!(
            "stack({{ id: \"root\", gap: space(0), children: [layer({{ id: \"l\", layer: \"toast\", place: \"top-start\", {size} children: [text({{ id: \"t\", content: \"abcd\" }})] }})] }})"
        );
        has(&diags(&view), "SUI0108")
    };
    assert!(!make("width: 32, height: 20,"));
    assert!(make("width: 31, height: 20,"));
    assert!(make("width: 32, height: 19,"));
    assert!(!make(""), "auto size always fits");
}

#[test]
fn text_cols_must_hold_the_content_exactly() {
    // SUI-SPEC-M-ALIGN
    let wide = |cols: u32| {
        has(
            &diags(&format!(
                "text({{ id: \"t\", content: \"abcd\", cols: {cols} }})"
            )),
            "SUI0109",
        )
    };
    assert!(!wide(4));
    assert!(wide(3));
}

#[test]
fn buttons_inside_a_scrim_layer_are_not_inert_but_covered_base_buttons_are() {
    // SUI-SPEC-M-EVENTS, SUI-SPEC-M-LAYER-BOX
    let view = "stack({ id: \"root\", gap: space(1), children: [button({ id: \"base\", label: \"Base\", onPress: \"base_ev\" }), layer({ id: \"d\", layer: \"modal\", place: \"center\", scrim: true, children: [button({ id: \"inner\", label: \"Inner\", onPress: \"inner_ev\" })] })] })";
    let d = diags(view);
    let msgs: Vec<_> = d.iter().map(|x| x.message.as_str()).collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("button `inner` sends `inner_ev`")),
        "{msgs:?}"
    );
    assert!(
        !msgs.iter().any(|m| m.contains("button `base`")),
        "base is inert under the scrim: {msgs:?}"
    );
}

#[test]
fn may_cover_other_than_a_list_or_all_is_not_analysable() {
    // SUI-SPEC-M-LAYER-BOX
    let view = format!(
        "stack({{ id: \"root\", gap: space(0), children: [{}] }})",
        layer("center", "mayCover: \"some\", width: 10, height: 10,")
    );
    let d = diags(&view);
    assert!(has(&d, "SUI0105"), "{d:?}");
}

#[test]
fn const_reference_chains_have_no_depth_limit_when_staged() {
    // SUI-SPEC-M-CONST
    let chain = |hops: usize| {
        let mut src = String::from("const c0 = text({ id: \"t\", content: \"x\" });\n");
        for i in 1..=hops {
            src.push_str(&format!("const c{i} = c{};\n", i - 1));
        }
        src.push_str(&format!(
            "machine({{ id: \"m\", initial: \"a\", states: {{ a: {{ view: c{hops}, on: {{}} }} }} }});"
        ));
        check_source("m.ts", &src, &rules())
    };
    // Depth counts every nesting level (machine, states, state, view) plus each reference hop.
    assert!(chain(26).is_empty());
    assert!(chain(27).is_empty(), "staging has no nesting-depth limit");
}

#[test]
fn unanalysable_machine_without_a_span_is_reported_at_the_call() {
    // SUI-SPEC-M-EXTRACT
    let d = check_source("m.ts", "\n\nmachine(\"x\");", &rules());
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].location.line, d[0].location.column), (3, 9));
}

#[test]
fn space_diagnostic_lists_the_allowed_steps() {
    // SUI-SPEC-CHECK-SPACE
    let d = check_source("m.ts", "space(3);", &rules());
    assert_eq!(d[0].expected.as_deref(), Some("one of: 0, 1, 2, 4"));
    assert_eq!(
        d[0].help.as_deref(),
        Some("use one of the allowed steps: 0, 1, 2, 4")
    );
}

#[test]
fn elements_touching_the_layer_on_the_right_or_below_are_not_covered() {
    // SUI-SPEC-M-OCCLUSION
    // Right edge: layer x 16..112; "tgt" starts exactly at x = 112 (after a 14-char text).
    let right = |layer_w: u32| {
        let view = format!(
            "stack({{ id: \"root\", gap: space(0), children: [row({{ id: \"r\", gap: space(0), children: [text({{ id: \"pad\", content: \"{}\" }}), text({{ id: \"tgt\", content: \"aa\" }})] }}), {}] }})",
            "a".repeat(14),
            layer("top-start", &format!("width: {layer_w}, height: 24, mayCover: [\"pad\", \"r\"],"))
        );
        diags(&view)
            .iter()
            .any(|d| d.code == "SUI0100" && d.message.contains("`tgt`"))
    };
    assert!(!right(96), "layer ends at x=112 where tgt starts");
    assert!(right(97), "one pixel further covers tgt");
    // Bottom edge: a centred 80x80 layer spans y 280..360; the 14th 20px text ends at y=280.
    let stacked = |rows: usize| {
        let texts: Vec<String> = (0..rows)
            .map(|i| format!("text({{ id: \"t{i}\", content: \"{}\" }})", "x".repeat(30)))
            .collect();
        let view = format!(
            "stack({{ id: \"root\", gap: space(0), children: [{}, {}] }})",
            texts.join(", "),
            layer("center", "width: 80, height: 80,")
        );
        has(&diags(&view), "SUI0100")
    };
    assert!(
        !stacked(14),
        "14th text ends at y=280, exactly the layer top"
    );
    assert!(stacked(15), "15th text starts inside the layer");
}
