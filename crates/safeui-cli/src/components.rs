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
    {"kind": "layer", "props": {"id": "string", "layer": "name from rules.layers", "place": "top-start|top-end|bottom-start|bottom-end|center", "padding?": "space(step)", "gap?": "space(step)", "background?": "color(name)", "border?": "color(name) outline", "radius?": "radius(step)", "scrim?": "true dims the viewport behind it (modal) and covers everything on purpose", "mayCover?": "ids of base-view nodes it may cover on purpose, or \"all\"", "width?": "px, omit to size to content", "height?": "px, omit to size to content", "children": "View[] laid out as a column inside padding"}, "layout": "overlay placed in the viewport with a 16px margin; not part of the flow; content larger than an explicit size is SUI0108"},
    {"kind": "canvas", "props": {"id": "string", "width": "px (the window)", "height": "px", "contentWidth?": "px: the space shapes live in (default: the window)", "contentHeight?": "px", "zoom?": "{ key: intKey } percent, min >= 10", "panX?": "{ key: intKey } within 0..contentWidth", "panY?": "{ key: intKey }", "label?": "accessible name", "children": "shape(...) nodes (each(...) is spread in)"}, "layout": "a fixed window onto zoomable, pannable content, clipped; shapes sit at explicit positions (SUI-SPEC-M-CANVAS, SUI-SPEC-M-CANVAS-VIEW)"},
    {"kind": "shape", "props": {"id": "string", "form?": "rect|ellipse|label|group", "x": "number or { key: intKey } (a derived int works)", "y": "number or { key }", "w": "number or { key }", "h": "number or { key }", "children?": "shapes inside a group: positions relative to it", "fill?": "color(name)", "fillBy?": "{ key: choiceKey } whose options are palette names (SUI0161)", "label?": "string, or parts like a text content (val(...))", "onPress?": "event with arg?", "draggable?": "true, or { x?: intKey, y?: intKey, unit?: px per step }: the pointer moves those plain int keys (SUI0160); a handle can drag another shape's w and h", "onGrab?": "event when a drag starts (record undo state)", "onMoved?": "event when a drag ends"}, "layout": "only inside a canvas or a group (SUI0162); the checker proves from the int ranges that every shape stays inside its container (SUI0160)"},
    {"kind": "island", "props": {"id": "string", "component": "what it is, e.g. map (for the trust report)", "width": "px", "height": "px", "label": "accessible name", "role?": "ARIA role, default application", "events?": "events it may send; the state must handle each (SUI0152)", "tested?": "path of the browser contract test; without it SUI0153 needs_review"}, "layout": "a fixed width x height box like an image; use only for existing components the checker cannot look inside; rules.yaml max_islands bounds them (SUI0154)"}
  ],
  "machine": {
    "shape": "machine({ id, initial, context?: { <key>: \"<initial string>\" }, states: { <name>: { view, on: { <event>: <state> }, after?: { ms, to } } } })",
    "notes": [
      "state ids and node ids are unique per state view, not per machine",
      "after is a declared timeout (no timers exist in the library); its target counts for reachability",
      "the file is executed in a deterministic sandbox (no Date, eval, Math.random, network): loops, helpers and array methods are fine; a script that throws is SUI0130"
    ]
  },
  "features": [
    "i18n({ key, locales: { en: {...}, ja: {...} } }) returns { locale, tr }: `locale` is a choice to put in context (bind a select, persist with storage), `tr(\"message\", { name: val(...) })` gives the parts of a text or label per language; every language is checked for width, completeness and matching placeholders",
    "files: { name: fileInput({ pick, accept, maxKb }) } on the machine: the user picks a file through the host; the key becomes ready, rejected.type or rejected.size by the declaration; every state that shows it renders all outcomes (SUI0175) and the declaration must be complete (SUI0176); scenarios script { file, type, kb }",
    "reorder({ id, labels, width, rowHeight }, state): a list of rows the user reorders by dragging; the positions stay a permutation (`distinct: true` on the update that writes them), proved by running the reducer over every drop (exhaustive up to 4 rows); scenarios drag with { input: { key: value } }",
    "commands on a transition: { to, focus: \"node-id\", copy: \"key\" } asks the host to move keyboard focus to a button/input/select/toggle of the target state and to put a context key's text on the clipboard (SUI0173, SUI0174); scenarios expect { focus, copied }",
    "sockets: { name: socket({ open, retry: { max }, messages: { kind: { payload?, update: { reads, writes, fn } } } }) } on the machine: a live connection owned by the environment (idle | connecting | open | reconnecting | closed | failed); every state that shows it renders all of them (SUI0170), it is connected by an event someone handles (SUI0171), reconnection is bounded (SUI0172), and each message reducer is run over every payload; scenarios script { socket, as: \"open\" | \"drop\" | \"close\" } and { message: \"socket.kind\", with }; a message while not open is a protocol error",
    "storage: { name, keys, version, migrate?: [{ from, samples, fn }], discardOlder?, status? } on the machine: the listed keys survive a reload through the host's storage port; stored data is migrated from older versions, held to the declared domains and ignored when corrupt (SUI0166, SUI0167); scenarios restart the app with { reload: \"stored\" | \"empty\" | \"corrupt\" | \"full\" | { version, values } }",
    "update: on a transition `{ to, update: { reads: [keys], writes: [keys], fn: fn((ctx, arg) => patch) } }` is a whole-store reducer (undo, copying one key into another, moving several keys together); the patch is held to the declared domains (SUI0131) and is checked over everything it reads (SUI0132 when only sampled)",
    "derived ints: t.derive({ from, min, max, fn }) is a number computed from other keys with a declared range; shapes, lists and texts use it like any int, and every range proof uses the declared range",
    "keys: on a state, `keys: { \"ctrl+z\": \"undo\", Delete: \"del\", ArrowLeft: \"left\" }` binds keyboard chords to events (SUI0163, SUI0164); scenarios press them with { key }",
    "each({ count, max, item, resource? }) is list that returns the nodes themselves: use it for a dynamic number of shapes in a canvas",
    "unknown properties are errors (`compact: true` is not `size: \"compact\"`): the message names the property and suggests the right one",
    "canvas({ id, width, height, children: [shape(...)] }): free positioning for editors and design tools; bind x/y/w/h to t.int keys and the checker proves the shapes cannot leave the canvas whatever the user drags or types",
    "context: { key: \"text\" | int({ value, min, max }) | choice({ value, options }) | t.text({ value, maxLen, narrow? }) }; the t namespace has t.int, t.choice, t.text, t.derive",
    "set: { key: \"+1\" | \"-1\" | number | \"$arg\" | fn((cur, arg) => next) }: a fn is run by the checker on every (cur, arg) of the declared domain (SUI0131; over 4096 inputs it is sampled: SUI0132)",
    "derived: { key: t.derive({ from: [keys], options: [...], fn: fn((ctx) => option) }) }: computed values (validation state, tier); every option must be produced (SUI0133); never set",
    "resources: { name: resource({ load: event, retry?: { max }, concurrency?: latest|cancel|queue|ignore, errors?: { kind: { recover?: event } }, request?: { method, path }, responses?: { outcome: { status, body } } }) }: the environment owns the value (idle|loading|empty|ok|error|timeout, or error.<kind>); every state that shows it must render each (SUI0134), offer a retry button (SUI0136), handle `load` (SUI0135)",
    "list({ id, count: intKey, max, item: (i) => node, empty?, resource?, gap }): a bounded list; the count int must be 0..max (SUI0138); with resource it shows items while ok and empty while empty",
    "stack({ scroll: px }): a fixed-height viewport onto taller content; text content from a t.text key needs cols that fit its worst case or overflow: clip|ellipsis",
    "environment: { key: choice({ value, options }) }: values the environment owns (online, role, flags); scenarios change them, the app cannot set them",
    "routes: [{ path: \"/items/:id\", state, title? } | { path, redirect }], notFound: state; :params are bounded context keys; URL<->state is proven (SUI0141-0144)",
    "scenarios: [{ name, steps: [{ press, arg? } | { respond: resource, as: outcome, with? } | { tick: ms } | { environment: {...} } | { expect: { state?, ctx?, visible?, hidden? } }] }]: deterministic scripts the checker runs (SUI0140)",
    "rules.yaml may list viewports (every screen is checked at each size) and themes (contrast per theme)",
    "needs_review findings can be recorded in a ledger (`safeui check --ledger f.json`, template from `safeui ledger-template`)"
  ],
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
            "icon", "layer", "island", "canvas", "shape",
        ] {
            assert!(kinds.contains(&k), "spec lacks {k}");
            assert!(
                ts.contains(&format!("readonly kind: \"{k}\"")),
                "TS lacks {k}"
            );
        }
        assert_eq!(kinds.len(), 14);
    }
}
