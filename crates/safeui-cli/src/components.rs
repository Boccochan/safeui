//! Machine-readable component spec (SUI-SPEC-CLI-RULES). Mirrors packages/ui/src/view.ts.

pub const SPEC: &str = r#"{
  "components": [
    {"kind": "stack", "props": {"id": "string", "gap": "space(step)", "background?": "color(name)", "children": "View[]"}},
    {"kind": "text", "props": {"id": "string", "content": "string", "color?": "color(name)"}},
    {"kind": "button", "props": {"id": "string", "label": "string", "onPress": "statechart event name"}}
  ],
  "rules": [
    "every node needs a unique id",
    "styles use only color() and space() tokens",
    "state changes are statechart transitions; no effects, timers or DOM access"
  ]
}"#;
