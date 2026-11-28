//! Structural layout diff (SUI-SPEC-DIFF): compares rectangles, not pixels.
//!
//! Nodes are keyed by (machine, state, id) so the same UI compared across revisions or
//! renamed files still lines up. A node that only moved because its parent moved by the
//! same amount is `derived`; by default only root causes are reported.

use serde_json::{json, Value};
use std::collections::BTreeMap;

type Key = (String, String, String); // machine, state, node id
type Rect = (f64, f64, f64, f64);

struct Node {
    rect: Rect,
    parent: Option<String>,
    file: String,
}

fn nodes(layout: &Value) -> Result<BTreeMap<Key, Node>, String> {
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
                    text("machine"),
                    text("state"),
                    n["id"].as_str().unwrap_or_default().to_string(),
                ),
                Node {
                    rect: (num("x"), num("y"), num("w"), num("h")),
                    parent: n["parent"].as_str().map(String::from),
                    file: text("file"),
                },
            );
        }
    }
    Ok(out)
}

fn delta(a: &Rect, b: &Rect) -> (f64, f64) {
    (b.0 - a.0, b.1 - a.1)
}

/// Changes sorted by (machine,state,id). `include_derived` keeps children that only follow
/// their parent; they are always flagged `"derived": true`.
pub fn diff(before: &Value, after: &Value, include_derived: bool) -> Result<Vec<Value>, String> {
    let (a, b) = (nodes(before)?, nodes(after)?);
    let mut keys: Vec<&Key> = a.keys().chain(b.keys()).collect();
    keys.sort();
    keys.dedup();
    let mut out = Vec::new();
    for k in keys {
        let (kind, x, y, derived) = match (a.get(k), b.get(k)) {
            (None, Some(n)) => ("added", None, Some(n), false),
            (Some(n), None) => ("removed", Some(n), None, false),
            (Some(x), Some(y)) if x.rect != y.rect => {
                let moved = x.rect.0 != y.rect.0 || x.rect.1 != y.rect.1;
                let resized = x.rect.2 != y.rect.2 || x.rect.3 != y.rect.3;
                let kind = match (moved, resized) {
                    (true, true) => "moved_resized",
                    (true, false) => "moved",
                    _ => "resized",
                };
                // Derived: only moved, and the parent moved by exactly the same delta.
                let derived = kind == "moved"
                    && y.parent.as_ref().is_some_and(|p| {
                        let pk = (k.0.clone(), k.1.clone(), p.clone());
                        matches!((a.get(&pk), b.get(&pk)), (Some(pa), Some(pb))
                            if delta(&pa.rect, &pb.rect) == delta(&x.rect, &y.rect)
                                && pa.rect.2 == pb.rect.2 && pa.rect.3 == pb.rect.3)
                    });
                (kind, Some(x), Some(y), derived)
            }
            _ => continue,
        };
        if derived && !include_derived {
            continue;
        }
        let r = |o: Option<&Node>| {
            o.map(|n| json!({"x": n.rect.0, "y": n.rect.1, "w": n.rect.2, "h": n.rect.3}))
        };
        let file = y.or(x).map(|n| n.file.clone()).unwrap_or_default();
        out.push(json!({
            "change": kind, "derived": derived, "file": file, "machine": k.0, "state": k.1,
            "id": k.2, "before": r(x), "after": r(y),
        }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    type N<'a> = (&'a str, Option<&'a str>, f64, f64, f64, f64);

    fn layout(file: &str, nodes: &[N]) -> Value {
        let nodes: Vec<_> = nodes
            .iter()
            .map(|(id, p, x, y, w, h)| json!({"id": id, "parent": p, "x": x, "y": y, "w": w, "h": h}))
            .collect();
        json!({"states": [{"file": file, "machine": "m", "state": "s", "nodes": nodes}]})
    }

    fn ids(v: &[Value]) -> Vec<(String, String)> {
        v.iter()
            .map(|c| {
                (
                    c["id"].as_str().unwrap().into(),
                    c["change"].as_str().unwrap().into(),
                )
            })
            .collect()
    }

    #[test]
    fn identical_layouts_have_no_changes() {
        // SUI-SPEC-DIFF
        let l = layout("f.ts", &[("a", None, 0.0, 0.0, 10.0, 10.0)]);
        assert!(diff(&l, &l, false).unwrap().is_empty());
    }

    #[test]
    fn classifies_changes_in_sorted_order() {
        // SUI-SPEC-DIFF
        let before = layout(
            "f.ts",
            &[
                ("a", None, 0.0, 0.0, 10.0, 10.0),
                ("b", None, 0.0, 0.0, 5.0, 5.0),
                ("c", None, 1.0, 1.0, 5.0, 5.0),
                ("d", None, 0.0, 0.0, 1.0, 1.0),
            ],
        );
        let after = layout(
            "f.ts",
            &[
                ("a", None, 4.0, 0.0, 10.0, 10.0),
                ("b", None, 0.0, 0.0, 6.0, 5.0),
                ("d", None, 2.0, 2.0, 3.0, 3.0),
                ("e", None, 0.0, 0.0, 1.0, 1.0),
            ],
        );
        let got = ids(&diff(&before, &after, false).unwrap());
        let expect = [
            ("a", "moved"),
            ("b", "resized"),
            ("c", "removed"),
            ("d", "moved_resized"),
            ("e", "added"),
        ];
        assert_eq!(got, expect.map(|(i, c)| (i.to_string(), c.to_string())));
    }

    #[test]
    fn file_path_is_not_part_of_the_key() {
        // SUI-SPEC-DIFF
        let a = layout("old/f.ts", &[("a", None, 0.0, 0.0, 1.0, 1.0)]);
        let b = layout("new/f.ts", &[("a", None, 0.0, 0.0, 1.0, 1.0)]);
        assert!(diff(&a, &b, false).unwrap().is_empty());
    }

    #[test]
    fn children_following_their_parent_are_derived() {
        // SUI-SPEC-DIFF: root moved by +10; child moved by +10 (derived); sibling moved by +3 (own cause).
        let before = layout(
            "f.ts",
            &[
                ("root", None, 0.0, 0.0, 50.0, 50.0),
                ("kid", Some("root"), 0.0, 5.0, 5.0, 5.0),
                ("odd", Some("root"), 0.0, 5.0, 5.0, 5.0),
            ],
        );
        let after = layout(
            "f.ts",
            &[
                ("root", None, 0.0, 10.0, 50.0, 50.0),
                ("kid", Some("root"), 0.0, 15.0, 5.0, 5.0),
                ("odd", Some("root"), 0.0, 18.0, 5.0, 5.0),
            ],
        );
        let roots = ids(&diff(&before, &after, false).unwrap());
        assert_eq!(
            roots,
            [
                ("odd".to_string(), "moved".to_string()),
                ("root".to_string(), "moved".to_string())
            ]
        );
        let all = diff(&before, &after, true).unwrap();
        assert_eq!(all.len(), 3);
        let kid = all.iter().find(|c| c["id"] == "kid").unwrap();
        assert_eq!(kid["derived"], true);
    }

    #[test]
    fn a_move_along_one_axis_only_is_moved_not_resized() {
        // SUI-SPEC-DIFF
        let a = layout("f.ts", &[("n", None, 0.0, 0.0, 5.0, 5.0)]);
        let only_x = layout("f.ts", &[("n", None, 3.0, 0.0, 5.0, 5.0)]);
        let only_y = layout("f.ts", &[("n", None, 0.0, 3.0, 5.0, 5.0)]);
        assert_eq!(ids(&diff(&a, &only_x, false).unwrap())[0].1, "moved");
        assert_eq!(ids(&diff(&a, &only_y, false).unwrap())[0].1, "moved");
    }

    #[test]
    fn moved_and_resized_needs_either_a_move_or_a_resize_to_be_detected_separately() {
        // SUI-SPEC-DIFF
        let a = layout("f.ts", &[("n", None, 0.0, 0.0, 5.0, 5.0)]);
        let grew_w = layout("f.ts", &[("n", None, 2.0, 0.0, 9.0, 5.0)]);
        let grew_h = layout("f.ts", &[("n", None, 2.0, 0.0, 5.0, 9.0)]);
        assert_eq!(
            ids(&diff(&a, &grew_w, false).unwrap())[0].1,
            "moved_resized"
        );
        assert_eq!(
            ids(&diff(&a, &grew_h, false).unwrap())[0].1,
            "moved_resized"
        );
        let only_w = layout("f.ts", &[("n", None, 0.0, 0.0, 9.0, 5.0)]);
        assert_eq!(ids(&diff(&a, &only_w, false).unwrap())[0].1, "resized");
    }

    #[test]
    fn derived_moves_are_detected_on_the_x_axis_too() {
        // SUI-SPEC-DIFF
        let before = layout(
            "f.ts",
            &[
                ("root", None, 0.0, 0.0, 50.0, 50.0),
                ("kid", Some("root"), 5.0, 0.0, 5.0, 5.0),
            ],
        );
        let after = layout(
            "f.ts",
            &[
                ("root", None, 10.0, 0.0, 50.0, 50.0),
                ("kid", Some("root"), 15.0, 0.0, 5.0, 5.0),
            ],
        );
        let roots = ids(&diff(&before, &after, false).unwrap());
        assert_eq!(roots, [("root".to_string(), "moved".to_string())]);
    }
    #[test]
    fn malformed_input_is_an_error() {
        // SUI-SPEC-DIFF
        assert!(diff(&json!({}), &json!({}), false).is_err());
    }
}
