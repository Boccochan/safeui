//! Verification of pure `fn(...)` reducers used in `set` by executing them over the declared domain
//! (SUI-SPEC-M-FN-SET, ADR 0008).
//!
//! `set: { count: fn((cur, arg) => ...) }` is lowered by the model to the op `fn:<id>`. For every such
//! op on an int, the checker runs the real function (in the staging [`Session`]) on every `(cur, arg)`
//! the declared domain allows: `cur` ranges over the int's range narrowed by the source state's `with`,
//! `arg` over the `arg` of every button that sends the event (or null). The result must be an integer
//! inside the int's range and inside the target state's `with` for that key.

use crate::locate;
use crate::machine_check::{branch_cond, collect_all_nodes, narrow, narrow_args};
use crate::model::{Inv, Kind, Machine};
use crate::stage::{Assurance, Session};
use safeui_diag::{Diagnostic, Severity};

/// At most this many `(cur, arg)` inputs are run; beyond it the domain is sampled (needs_review).
const MAX_INPUTS: usize = 4096;

pub fn fn_id(op: &str) -> Option<u32> {
    op.strip_prefix("fn:")?.parse().ok()
}

/// SUI0131 (a function breaks a rule on a concrete input) and SUI0132 (only a sample was run).
pub fn check_fn_sets(file: &str, source: &str, m: &Machine, session: &Session) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all_nodes(&s.view, &mut all);
        // (event, target, set, guard): a guard narrows the inputs a function can see
        type Edge<'a> = (
            String,
            String,
            &'a std::collections::BTreeMap<String, String>,
            Option<crate::model::WhenExpr>,
        );
        let mut edges: Vec<Edge<'_>> = Vec::new();
        for (event, to) in &s.on {
            match s.guards.get(event) {
                Some(bs) => {
                    for (i, b) in bs.iter().enumerate() {
                        edges.push((event.clone(), b.to.clone(), &b.set, branch_cond(bs, i)));
                    }
                }
                None => {
                    if let Some(set) = s.sets.get(event) {
                        edges.push((event.clone(), to.clone(), set, None));
                    }
                }
            }
        }
        if let Some((_, to)) = &s.after {
            match s.guards.get("$after") {
                Some(bs) => {
                    for (i, b) in bs.iter().enumerate() {
                        edges.push(("$after".into(), b.to.clone(), &b.set, branch_cond(bs, i)));
                    }
                }
                None => {
                    if let Some(set) = s.sets.get("$after") {
                        edges.push(("$after".into(), to.clone(), set, None));
                    }
                }
            }
        }
        for (event, to, set, cond) in edges {
            for (key, op) in set {
                let Some(id) = fn_id(op) else { continue };
                let loc = locate(file, source, s.offset);
                let mut diag = |code: &str, severity: Severity, message: String, help: String| {
                    out.push(Diagnostic {
                        code: code.into(),
                        severity,
                        message,
                        location: loc.clone(),
                        expected: None,
                        found: None,
                        help: Some(help),
                        repro_path: vec![format!("state: {name}"), format!("event: {event}")],
                    });
                };
                let Some(int) = m.ints.get(key) else {
                    diag(
                        "SUI0131",
                        Severity::Error,
                        format!("`set` of event `{event}` in state `{name}`: a function can only set an int, and `{key}` is not an int in `context`"),
                        "declare the key as t.int({ value, min, max }), or use a literal".into(),
                    );
                    continue;
                };
                // the source values: the int's range narrowed by what `name` guarantees
                let (mut lo, mut hi) = (int.min, int.max);
                if let Some(Inv::Range(a, b)) = s.invariants.get(key) {
                    lo = lo.max(*a);
                    hi = hi.min(*b);
                }
                if let Some(c) = &cond {
                    narrow(c, key, &mut lo, &mut hi);
                }
                // the values the target accepts
                let (mut tlo, mut thi) = (int.min, int.max);
                if let Some(Inv::Range(a, b)) =
                    m.states.get(&to).and_then(|t| t.invariants.get(key))
                {
                    tlo = tlo.max(*a);
                    thi = thi.min(*b);
                }
                let mut raw: Vec<String> = all
                    .iter()
                    .filter(|n| n.kind == Kind::Button && n.on_press == event)
                    .filter_map(|n| n.arg.clone())
                    .collect();
                let had_senders = !raw.is_empty();
                if let Some(c) = &cond {
                    narrow_args(c, &mut raw);
                }
                if had_senders && raw.is_empty() {
                    continue; // no sender can take this branch
                }
                let args: Vec<String> = if raw.is_empty() {
                    vec!["null".into()]
                } else {
                    raw.into_iter()
                        .map(|a| {
                            if a.parse::<f64>().is_ok() {
                                a
                            } else {
                                format!("{a:?}")
                            }
                        })
                        .collect()
                };
                let (lo_i, hi_i) = (lo.ceil() as i64, hi.floor() as i64);
                let span = (hi_i - lo_i + 1).max(0) as usize;
                let exhaustive = span.saturating_mul(args.len()) <= MAX_INPUTS;
                let curs: Vec<i64> = if exhaustive {
                    (lo_i..=hi_i).collect()
                } else {
                    // evenly spaced values including both ends (deterministic sample)
                    let n = (MAX_INPUTS / args.len()).max(2) as i64;
                    let mut v: Vec<i64> =
                        (0..n).map(|i| lo_i + (hi_i - lo_i) * i / (n - 1)).collect();
                    v.dedup();
                    v
                };
                let inputs: Vec<String> = curs
                    .iter()
                    .flat_map(|c| args.iter().map(move |a| format!("[{c},{a}]")))
                    .collect();
                let accept = |_: &str, out: &str| -> Option<String> {
                    match out.parse::<f64>() {
                        Ok(v) if v.fract() == 0.0 && v >= tlo && v <= thi => None,
                        Ok(v) if v.fract() == 0.0 => Some(format!(
                            "outside {tlo}..{thi}, the range `{to}` allows for `{key}`"
                        )),
                        _ => Some(format!("`{key}` must be set to an integer")),
                    }
                };
                let report = session.check_fn(id, &inputs, exhaustive, &accept);
                match report.violation {
                    Some(v) => diag(
                        "SUI0131",
                        Severity::Error,
                        format!(
                            "function in `set` of event `{event}` in state `{name}` for `{key}` fails on input {} (cur, arg): {}",
                            v.input, v.what
                        ),
                        "make the function total and keep its result inside the declared range (clamp with Math.min/Math.max, or guard the transition so that input cannot happen)".into(),
                    ),
                    None if report.assurance == Assurance::Sampled => diag(
                        "SUI0132",
                        Severity::NeedsReview,
                        format!(
                            "function in `set` of event `{event}` in state `{name}` for `{key}` was checked on a sample of {} inputs, not the whole domain",
                            report.inputs_run
                        ),
                        "narrow the domain (smaller int range, `with` on the state) so it can be checked exhaustively, or record a review".into(),
                    ),
                    None => {}
                }
            }
        }
    }
    out
}
