//! Machine-readable component spec (SUI-SPEC-CLI-RULES). Mirrors packages/ui/src/view.ts and machine.ts.

pub const SPEC: &str = r#"{
  "components": [
    {"kind": "stack", "props": {"id": "string", "gap": "space(step)", "border?": "color(name) outline", "radius?": "radius(step)", "padding?": "space(step) inside the box", "fill?": "true: as wide as the available width (root: viewport)", "fillHeight?": "true (root stack only): as tall as the viewport; use justify to push children down (SUI0125)", "justify?": "start|center|end|between: distribution along the height of a fillHeight stack", "align?": "start|center|end (horizontal)", "background?": "color(name)", "children": "View[]"}, "layout": "column; width = widest child, height = sum of children + gaps"},
    {"kind": "text", "props": {"id": "string", "content": "string", "cols?": "fixed width in display columns", "align?": "start|center|end: text alignment inside the cols box (no layout effect)", "variant?": "body|heading|caption", "wrap?": "true: wrap inside a cols-wide box (cols <= 30; wide characters wrap between characters)", "color?": "color(name)"}, "layout": "8px per display cell (wide characters count 2), 20px high"},
    {"kind": "row", "props": {"id": "string", "gap": "space(step)", "border?": "color(name) outline", "radius?": "radius(step)", "padding?": "space(step) inside the box", "fill?": "true: as wide as the available width; fill children of a fill row share the width equally (SUI0119 if the row is not fill)", "justify?": "start|center|end|between: distribution along a fill row", "align?": "start|center|end (vertical)", "background?": "color(name)", "children": "View[]"}, "layout": "horizontal; width = sum of children + gaps, height = tallest child"},
    {"kind": "button", "props": {"id": "string", "label": "string, or parts mixing strings and val(...) (then cols is required)", "cols?": "fixed label width in columns", "onPress": "event name; the state's `on` must handle it (SUI0107)", "size?": "regular|compact: compact is 8px per cell + 16px wide and 32px high (dense grids)", "arg?": "string|number passed with the event; `set: { key: \"$arg\" }` stores it into an int (must be within its range, SUI0123)", "background?": "color(name)", "color?": "color(name)", "radius?": "radius(step)"}, "layout": "8px per display cell + 32px, 40px high"},
    {"kind": "input", "props": {"id": "string", "placeholder?": "string", "cols?": "width in display columns, default 20", "onInput?": "event name; if set the state's `on` must handle it", "bind?": "key declared in the machine's context; the input shows and edits that value (SUI0110)"}, "layout": "8px per column + 16px wide, 40px high"},
    {"kind": "toggle", "props": {"id": "string", "label": "string", "bind": "context key declared in the machine's context: \"\" = off, anything else = on (SUI0110)", "onToggle": "event name; the state's `on` must handle it (SUI0107); flip the value with applyToggle"}, "layout": "20px box + 8px gap + 8px per label cell wide, 40px high"},
    {"kind": "select", "props": {"id": "string", "options": "string[]: distinct choices shown side by side", "bind": "context key declared in the machine's context; its value is the selected option (SUI0110, initial value must be an option: SUI0121)", "onSelect": "event name; the state's `on` must handle it (SUI0107); store the option with applyInput"}, "layout": "options side by side, each 8px per cell + 32px wide; 40px high"},
    {"kind": "progress", "props": {"id": "string", "value?": "literal number, 0..max (or bind)", "bind?": "context key of an int({ value, min, max }) within 0..max; the fill follows its value (SUI0122)", "max": "number > 0 (SUI0122)", "cols?": "track width in columns, default 20"}, "layout": "8px per column wide, 12px high"},
    {"kind": "image", "props": {"id": "string", "asset": "name from rules.yaml assets (SUI0128)", "alt": "non-empty alternative text (SUI0129)", "width": "px, 1..2000", "height": "px, 1..2000"}, "layout": "a fixed width x height box"},
    {"kind": "icon", "props": {"id": "string", "name": "search|close|check|menu|star|user|mail|home|settings|plus|minus|arrow-left|arrow-right (SUI0128)", "label": "non-empty accessible name (SUI0129)"}, "layout": "24x24"},
    {"kind": "layer", "props": {"id": "string", "layer": "name from rules.layers", "place": "top-start|top-end|bottom-start|bottom-end|center", "padding?": "space(step)", "gap?": "space(step)", "background?": "color(name)", "border?": "color(name) outline", "radius?": "radius(step)", "scrim?": "true dims the viewport behind it (modal) and covers everything on purpose", "mayCover?": "ids of base-view nodes it may cover on purpose, or \"all\"", "width?": "px, omit to size to content", "height?": "px, omit to size to content", "children": "View[] laid out as a column inside padding"}, "layout": "overlay placed in the viewport with a 16px margin; not part of the flow; content larger than an explicit size is SUI0108"}
  ],
  "machine": {
    "shape": "machine({ id, initial, context?: { <key>: \"<initial string>\" }, states: { <name>: { view, on: { <event>: <state> }, after?: { ms, to } } } })",
    "notes": [
      "state ids and node ids are unique per state view, not per machine",
      "after is a declared timeout (no timers exist in the library); its target counts for reachability",
      "declare views as literals, top-level consts or pure helper functions (const declarations then return; template literals, ternaries on known booleans and .map over known arrays are fine); anything the checker cannot evaluate statically becomes SUI0105"
    ]
  },
  "when": "any node may set when: { key, is: \"empty\"|\"nonempty\" } or { key, is: \"shorterThan\", n } or { key, is: \"equals\"|\"notEquals\", value } or { key, is: \"differs\"|\"same\", from } on machine context keys; every realisable combination of conditions is checked as its own variant (max 4 conditions, SUI0116)",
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
        for k in [
            "stack", "row", "text", "button", "input", "toggle", "select", "progress", "image",
            "icon", "layer",
        ] {
            assert!(kinds.contains(&k), "spec lacks {k}");
            assert!(
                ts.contains(&format!("readonly kind: \"{k}\"")),
                "TS lacks {k}"
            );
        }
        assert_eq!(kinds.len(), 11);
    }
}
