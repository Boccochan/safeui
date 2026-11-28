//! Structural layout diff (SUI-SPEC-DIFF): compares rectangles, not pixels.

use serde_json::{json, Value};
use std::collections::BTreeMap;

type Key = (String, String, String, String); // file, machine, state, node id
type Rect = (f64, f64, f64, f64);

fn rects(layout: &Value) -> Result<BTreeMap<Key, Rect>, String> {
    let mut out = BTreeMap::new();
    let states = layout["states"]
        .as_array()
        .ok_or("layout has no `states` array")?;
    for s in states {
        let text = |k: &str| s[k].as_str().unwrap_or_default().to_string();
        for n in s["nodes"].as_array().ok_or("state has no `nodes` array")? {
            let num = |k: &str| n[k].as_f64().unwrap_or(f64::NAN);
            out.insert(
                (
                    text("file"),
                    text("machine"),
                    text("state"),
                    n["id"].as_str().unwrap_or_default().to_string(),
                ),
                (num("x"), num("y"), num("w"), num("h")),
            );
        }
    }
    Ok(out)
}

/// Returns the list of changes; empty means identical. BTreeMap order makes it deterministic.
pub fn diff(before: &Value, after: &Value) -> Result<Vec<Value>, String> {
    let (a, b) = (rects(before)?, rects(after)?);
    let mut keys: Vec<&Key> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    let mut out = Vec::new();
    for k in keys {
        let change = match (a.get(k), b.get(k)) {
            (None, Some(r)) => ("added", None, Some(*r)),
            (Some(r), None) => ("removed", Some(*r), None),
            (Some(x), Some(y)) if x != y => {
                let moved = x.0 != y.0 || x.1 != y.1;
                let resized = x.2 != y.2 || x.3 != y.3;
                let kind = match (moved, resized) {
                    (true, true) => "moved_resized",
                    (true, false) => "moved",
                    _ => "resized",
                };
                (kind, Some(*x), Some(*y))
            }
            _ => continue,
        };
        let r = |o: Option<Rect>| o.map(|(x, y, w, h)| json!({"x": x, "y": y, "w": w, "h": h}));
        out.push(json!({
            "change": change.0, "file": k.0, "machine": k.1, "state": k.2, "id": k.3,
            "before": r(change.1), "after": r(change.2),
        }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(nodes: &[(&str, f64, f64, f64, f64)]) -> Value {
        let nodes: Vec<_> = nodes
            .iter()
            .map(|(id, x, y, w, h)| json!({"id": id, "x": x, "y": y, "w": w, "h": h}))
            .collect();
        json!({"states": [{"file": "f.ts", "machine": "m", "state": "s", "nodes": nodes}]})
    }

    #[test]
    fn identical_layouts_have_no_changes() {
        // SUI-SPEC-DIFF
        let l = layout(&[("a", 0.0, 0.0, 10.0, 10.0)]);
        assert!(diff(&l, &l).unwrap().is_empty());
    }

    #[test]
    fn classifies_changes_in_sorted_order() {
        // SUI-SPEC-DIFF
        let before = layout(&[
            ("a", 0.0, 0.0, 10.0, 10.0),
            ("b", 0.0, 0.0, 5.0, 5.0),
            ("c", 1.0, 1.0, 5.0, 5.0),
            ("d", 0.0, 0.0, 1.0, 1.0),
        ]);
        let after = layout(&[
            ("a", 4.0, 0.0, 10.0, 10.0),
            ("b", 0.0, 0.0, 6.0, 5.0),
            ("d", 2.0, 2.0, 3.0, 3.0),
            ("e", 0.0, 0.0, 1.0, 1.0),
        ]);
        let kinds: Vec<(String, String)> = diff(&before, &after)
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c["id"].as_str().unwrap().into(),
                    c["change"].as_str().unwrap().into(),
                )
            })
            .collect();
        let expect = [
            ("a", "moved"),
            ("b", "resized"),
            ("c", "removed"),
            ("d", "moved_resized"),
            ("e", "added"),
        ];
        assert_eq!(kinds, expect.map(|(i, c)| (i.to_string(), c.to_string())));
    }

    #[test]
    fn malformed_input_is_an_error() {
        // SUI-SPEC-DIFF
        assert!(diff(&json!({}), &json!({})).is_err());
    }
}
