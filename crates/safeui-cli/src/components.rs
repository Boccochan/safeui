//! Machine-readable component spec (SUI-SPEC-CLI-RULES). Mirrors packages/ui/src/view.ts and machine.ts.

pub const SPEC: &str = r#"{
  "components": [
    {"kind": "stack", "props": {"id": "string", "gap": "space(step)", "background?": "color(name)", "children": "View[]"}, "layout": "column; width = widest child, height = sum of children + gaps"},
    {"kind": "text", "props": {"id": "string", "content": "string", "color?": "color(name)"}, "layout": "8px per display cell (wide characters count 2), 20px high"},
    {"kind": "button", "props": {"id": "string", "label": "string", "onPress": "event name; the state's `on` must handle it (SUI0107)"}, "layout": "8px per display cell + 32px, 40px high"},
    {"kind": "layer", "props": {"id": "string", "layer": "name from rules.layers", "place": "top-start|top-end|bottom-start|bottom-end|center", "width": "px", "height": "px", "mayCover?": "ids of base-view buttons this layer may cover on purpose (modals); covered buttons are inert", "children": "View[]"}, "layout": "overlay placed in the viewport with a 16px margin; not part of the stack flow"}
  ],
  "machine": {
    "shape": "machine({ id, initial, states: { <name>: { view, on: { <event>: <state> }, after?: { ms, to } } } })",
    "notes": [
      "state ids and node ids are unique per state view, not per machine",
      "after is a declared timeout (no timers exist in the library); its target counts for reachability",
      "declare everything as literals or top-level consts; arrays of known consts may be spread"
    ]
  },
  "rules": [
    "every node needs a unique id within its state's view",
    "styles use only color() and space() tokens",
    "state changes are statechart transitions; no effects, timers or DOM access"
  ]
}"#;

#[cfg(test)]
mod tests {
    use super::SPEC;

    #[test]
    fn spec_lists_every_view_kind_of_the_ts_library() {
        // SUI-SPEC-CLI-RULES
        let v: serde_json::Value = serde_json::from_str(SPEC).unwrap();
        let kinds: Vec<&str> = v["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["kind"].as_str().unwrap())
            .collect();
        let ts = include_str!("../../../packages/ui/src/view.ts");
        for k in ["stack", "text", "button", "layer"] {
            assert!(kinds.contains(&k), "spec lacks {k}");
            assert!(
                ts.contains(&format!("readonly kind: \"{k}\"")),
                "TS lacks {k}"
            );
        }
        assert_eq!(kinds.len(), 4);
    }
}
