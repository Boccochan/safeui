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

/// The inputs a pure function over `keys` is run on: one JSON args array `[{key: value, ...}]` per combination of the
/// declared domains (ints up to 64 values and choices exhaustively, texts on representative strings; over 4096
/// combinations a deterministic stride). The bool says the whole domain is covered. `Err(key)` names an undeclared key.
pub fn domain_inputs(m: &Machine, keys: &[String]) -> Result<(Vec<String>, bool), String> {
    let mut lists: Vec<(String, Vec<String>)> = Vec::new();
    let mut exhaustive = true;
    for from in keys {
        if let Some(i) = m.ints.get(from) {
            let (lo, hi) = (i.min.ceil() as i64, i.max.floor() as i64);
            let vals: Vec<i64> = if hi - lo < 64 {
                (lo..=hi).collect()
            } else {
                exhaustive = false;
                let mut v = vec![lo, hi, (lo + hi) / 2, i.initial as i64, lo + 1, hi - 1];
                v.sort_unstable();
                v.dedup();
                v
            };
            lists.push((from.clone(), vals.iter().map(|v| v.to_string()).collect()));
        } else if let Some(c) = m.choices.get(from) {
            lists.push((
                from.clone(),
                c.options.iter().map(|o| json_str(o)).collect(),
            ));
        } else if m.context.contains_key(from) {
            exhaustive = false;
            let max = m.strings.get(from).map_or(20.0, |s| s.max_len).min(64.0) as usize;
            lists.push((
                from.clone(),
                text_samples(max).iter().map(|s| json_str(s)).collect(),
            ));
        } else {
            return Err(from.clone());
        }
    }
    let mut combos: Vec<String> = vec![String::new()];
    for (key, vals) in &lists {
        combos = combos
            .iter()
            .flat_map(|prefix| {
                vals.iter().map(move |v| {
                    let sep = if prefix.is_empty() { "" } else { "," };
                    format!("{prefix}{sep}{}:{v}", json_str(key))
                })
            })
            .collect();
        if combos.len() > MAX_INPUTS * 8 {
            break;
        }
    }
    if combos.len() > MAX_INPUTS {
        exhaustive = false;
        let stride = combos.len().div_ceil(MAX_INPUTS);
        combos = combos.into_iter().step_by(stride).collect();
    }
    let inputs: Vec<String> = combos.iter().map(|c| format!("[{{{c}}}]")).collect();
    Ok((inputs, exhaustive))
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Representative strings for a text of unbounded content: the cases validators care about.
fn text_samples(max_len: usize) -> Vec<String> {
    let mut v: Vec<String> = [
        "", " ", "a", "ab", "abcdefgh", "a@b", "a@b.co", "123", "全角",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    v.push("x".repeat(max_len));
    v.retain(|s| s.chars().count() <= max_len);
    v.sort();
    v.dedup();
    v
}

/// SUI0123/SUI0131/SUI0132/SUI0133 for `derived` keys (SUI-SPEC-M-DERIVED): the function is run over the
/// domain of the keys it reads (ints and choices exhaustively, texts on representative samples); every
/// result must be one of `options`, and every option must be produced when the domain was exhaustive.
/// Sets the derived keys' initial values from the initial context.
pub fn check_derived(
    file: &str,
    source: &str,
    m: &mut Machine,
    session: &Session,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let loc = locate(file, source, m.offset);
    let mut diag = |code: &str, severity: Severity, message: String, help: String| {
        out.push(Diagnostic {
            code: code.into(),
            severity,
            message,
            location: loc.clone(),
            expected: None,
            found: None,
            help: Some(help),
            repro_path: vec![],
        });
    };
    let keys: Vec<String> = m.derived.keys().cloned().collect();
    for k in keys {
        let spec = m.derived[&k].clone();
        let (inputs, exhaustive) = match domain_inputs(m, &spec.from) {
            Ok(x) => x,
            Err(missing) => {
                diag(
                    "SUI0123",
                    Severity::Error,
                    format!("derived `{k}` reads `{missing}`, which is not declared in `context`"),
                    "declare the key in `context` (t.int, t.choice or t.text) or remove it from `from`".into(),
                );
                continue;
            }
        };
        let accept = |_: &str, o: &str| -> Option<String> {
            if let Some((lo, hi)) = spec.range {
                return match o.parse::<f64>() {
                    Ok(n) if n.fract() == 0.0 && n >= lo && n <= hi => None,
                    Ok(n) => Some(format!("{n} is outside the declared range {lo}..{hi}")),
                    Err(_) => Some("a derived int returns a number".to_string()),
                };
            }
            let v: Option<String> = o
                .strip_prefix('"')
                .and_then(|x| x.strip_suffix('"'))
                .map(String::from);
            match v {
                Some(s) if spec.options.contains(&s) => None,
                _ => Some(format!(
                    "not one of the options: {}",
                    spec.options.join(", ")
                )),
            }
        };
        let report = session.check_fn(spec.fn_id, &inputs, exhaustive, &accept);
        if let Some(v) = report.violation {
            diag(
                "SUI0131",
                Severity::Error,
                format!(
                    "derived `{k}`: the function fails on input {}: {}",
                    v.input, v.what
                ),
                "make the function total and return only values listed in `options`".into(),
            );
            continue;
        }
        if spec.range.is_some() {
            // a derived int has no list of options to cover; sampling is reported like for any function
            if !exhaustive {
                diag(
                    "SUI0132",
                    Severity::NeedsReview,
                    format!(
                        "derived `{k}` was checked on {} inputs, not the whole domain of {}, so its range is not proven",
                        report.inputs_run,
                        spec.from.join(", ")
                    ),
                    "read smaller ranges, or record a review".into(),
                );
            }
            continue;
        }
        let mut seen = std::collections::BTreeSet::new();
        for i in &inputs {
            if let Ok(o) = session.call(spec.fn_id, i) {
                seen.insert(o.trim_matches('"').to_string());
            }
        }
        if exhaustive {
            for o in &spec.options {
                if !seen.contains(o) {
                    diag(
                        "SUI0133",
                        Severity::Error,
                        format!(
                            "derived `{k}`: the option `{o}` is never produced over the whole domain of {}",
                            spec.from.join(", ")
                        ),
                        "remove the option (and the view that shows it) or fix the function; a state that can never happen is dead code".into(),
                    );
                }
            }
        } else {
            diag(
                "SUI0132",
                Severity::NeedsReview,
                format!(
                    "derived `{k}` was checked on {} representative inputs (texts cannot be enumerated), so which options are reachable is not proven",
                    report.inputs_run
                ),
                "read only ints/choices (exhaustive), bound the text (t.text maxLen) and keep the function simple, or record a review".into(),
            );
        }
    }
    // a derived key is computed, never set
    for (name, s) in &m.states {
        let branch = s.guards.values().flatten().map(|b| &b.set);
        for set in s.sets.values().chain(branch) {
            for key in set.keys().filter(|k| m.derived.contains_key(*k)) {
                out.push(Diagnostic {
                    code: "SUI0123".into(),
                    severity: Severity::Error,
                    message: format!(
                        "`set` in state `{name}` assigns `{key}`, which is derived (computed from {})",
                        m.derived[key].from.join(", ")
                    ),
                    location: locate(file, source, s.offset),
                    expected: None,
                    found: None,
                    help: Some("set the keys it is computed from instead".into()),
                    repro_path: vec![],
                });
            }
        }
    }
    out
}

/// SUI0147 / SUI0148 / SUI0149: route guards are pure functions run over the domain of the keys they read
/// (SUI-SPEC-M-ROUTE-GUARD). The result must be a boolean; the redirect target must be a declared route; a guard
/// that never says yes hides its route for ever, one that always says yes does nothing.
pub fn check_route_guards(
    file: &str,
    source: &str,
    m: &Machine,
    session: &Session,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let loc = locate(file, source, m.offset);
    let mut diag = |code: &str, message: String, help: String| {
        out.push(Diagnostic {
            code: code.into(),
            severity: Severity::Error,
            message,
            location: loc.clone(),
            expected: None,
            found: None,
            help: Some(help),
            repro_path: vec![],
        });
    };
    for r in &m.routes {
        let Some(g) = &r.guard else { continue };
        if !m.routes.iter().any(|x| x.path == g.otherwise) {
            diag(
                "SUI0148",
                format!(
                    "the guard of `{}` sends the user to `{}`, which is not a declared route",
                    r.path, g.otherwise
                ),
                "use the exact path of another route (a sign-in page, the home page)".into(),
            );
        }
        if g.otherwise == r.path {
            diag(
                "SUI0148",
                format!(
                    "the guard of `{}` sends the user back to the same route",
                    r.path
                ),
                "send them to a different page".into(),
            );
        }
        let (inputs, exhaustive) = match domain_inputs(m, &g.reads) {
            Ok(x) => x,
            Err(k) => {
                diag(
                    "SUI0141",
                    format!("the guard of `{}` reads `{k}`, which is not declared in `context` or `environment`", r.path),
                    "declare the key (t.int, t.choice, environment) so its values are known".into(),
                );
                continue;
            }
        };
        let accept = |_: &str, o: &str| -> Option<String> {
            (o != "true" && o != "false")
                .then(|| "a guard returns a boolean (true or false)".to_string())
        };
        let report = session.check_fn(g.fn_id, &inputs, exhaustive, &accept);
        if let Some(v) = report.violation {
            diag(
                "SUI0147",
                format!(
                    "the guard of `{}` fails on input {}: {}",
                    r.path, v.input, v.what
                ),
                "make the guard total and return a boolean".into(),
            );
            continue;
        }
        if exhaustive {
            let answers: std::collections::BTreeSet<String> = inputs
                .iter()
                .filter_map(|i| session.call(g.fn_id, i).ok())
                .collect();
            if !answers.contains("true") {
                diag(
                    "SUI0147",
                    format!("the guard of `{}` says no for every value of {}: the page can never be shown", r.path, g.reads.join(", ")),
                    "fix the guard, or remove the route".into(),
                );
            } else if !answers.contains("false") {
                diag(
                    "SUI0149",
                    format!(
                        "the guard of `{}` says yes for every value of {}: it guards nothing",
                        r.path,
                        g.reads.join(", ")
                    ),
                    "remove the guard, or fix it so some value is turned away".into(),
                );
            }
        }
    }
    out
}

/// Is `v` a legal value for the context key `key`? `None` when it is, else why not (the checker's and the run
/// time's one definition of "inside the declared domain").
pub(crate) fn value_problem(m: &Machine, key: &str, v: &serde_json::Value) -> Option<String> {
    if let Some(i) = m.ints.get(key) {
        return match v.as_f64() {
            Some(n) if n.fract() == 0.0 && n >= i.min && n <= i.max => None,
            Some(n) => Some(format!("{n} is outside {}..{}", i.min, i.max)),
            None => Some("an int needs a number".into()),
        };
    }
    if let Some(c) = m.choices.get(key) {
        return match v.as_str() {
            Some(s) if c.options.iter().any(|o| o == s) => None,
            _ => Some(format!("not one of: {}", c.options.join(", "))),
        };
    }
    match v.as_str() {
        Some(s) => match m.strings.get(key) {
            Some(sp) if s.chars().count() as f64 > sp.max_len => {
                Some(format!("longer than maxLen {}", sp.max_len))
            }
            _ => None,
        },
        None => Some("a text key needs a string".into()),
    }
}

/// Why the patch `o` returned by a reducer is not acceptable (`None` when it is): an object that names only the keys
/// the reducer declares as `writes`, with values inside those keys' declared domains.
fn patch_problem(m: &Machine, writes: &[String], distinct: bool, o: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(o).ok()?;
    let Some(patch) = v.as_object() else {
        return Some("an update returns an object of new values".into());
    };
    for (k, val) in patch {
        if !writes.contains(k) {
            return Some(format!("it returned `{k}`, which is not in `writes`"));
        }
        if let Some(why) = value_problem(m, k, val) {
            return Some(format!("`{k}`: {why}"));
        }
    }
    if distinct {
        let mut seen = Vec::new();
        for (k, val) in patch {
            if seen.contains(&val) {
                return Some(format!("`{k}` is given the value {val} that another key was given too, but the update says its values are all different"));
            }
            seen.push(val);
        }
    }
    None
}

/// SUI0131 / SUI0132 / SUI0123: whole-store reducers (`update: { reads, writes, fn }`, SUI-SPEC-M-UPDATE) are run over
/// the domain of the keys they read (and the args of the senders of the event); the patch they return may only name
/// keys they declare as `writes`, with values inside those keys' declared domains.
pub fn check_updates(file: &str, source: &str, m: &Machine, session: &Session) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all_nodes(&s.view, &mut all);
        let mut items: Vec<(String, crate::model::UpdateSpec)> = s
            .updates
            .iter()
            .map(|(e, u)| (e.clone(), u.clone()))
            .collect();
        for (e, bs) in &s.guards {
            for b in bs {
                if let Some(u) = &b.update {
                    if !items.iter().any(|(ie, iu)| ie == e && iu.fn_id == u.fn_id) {
                        items.push((e.clone(), u.clone()));
                    }
                }
            }
        }
        for (event, u) in items {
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
            let mut bad_decl = false;
            for k in &u.writes {
                if m.derived.contains_key(k)
                    || m.resources.contains_key(k)
                    || m.environment.contains(k)
                {
                    diag(
                        "SUI0123",
                        Severity::Error,
                        format!("the update of `{event}` in state `{name}` writes `{k}`, which is computed or owned by the environment"),
                        "write the keys it is computed from instead".into(),
                    );
                    bad_decl = true;
                } else if !(m.context.contains_key(k) || m.ints.contains_key(k)) {
                    diag(
                        "SUI0123",
                        Severity::Error,
                        format!("the update of `{event}` in state `{name}` writes `{k}`, which is not declared in `context`"),
                        "declare the key (t.int, t.choice, t.text) or remove it from `writes`".into(),
                    );
                    bad_decl = true;
                }
            }
            if bad_decl {
                continue;
            }
            let (base, mut exhaustive) = match domain_inputs(m, &u.reads) {
                Ok(x) => x,
                Err(k) => {
                    diag(
                        "SUI0123",
                        Severity::Error,
                        format!("the update of `{event}` in state `{name}` reads `{k}`, which is not declared in `context`"),
                        "declare the key or remove it from `reads`".into(),
                    );
                    continue;
                }
            };
            let mut args: Vec<String> = all
                .iter()
                .filter(|n| matches!(n.kind, Kind::Button | Kind::Shape) && n.on_press == event)
                .filter_map(|n| n.arg.clone())
                .map(|a| {
                    if a.parse::<f64>().is_ok() {
                        a
                    } else {
                        format!("{a:?}")
                    }
                })
                .collect();
            if args.is_empty() {
                args.push("null".into());
            }
            let mut inputs: Vec<String> = base
                .iter()
                .flat_map(|b| {
                    let head = b.strip_suffix(']').unwrap_or(b).to_string();
                    args.iter().map(move |a| format!("{head},{a}]"))
                })
                .collect();
            if inputs.len() > MAX_INPUTS {
                exhaustive = false;
                let stride = inputs.len().div_ceil(MAX_INPUTS);
                inputs = inputs.into_iter().step_by(stride).collect();
            }
            let accept = |_: &str, o: &str| patch_problem(m, &u.writes, u.distinct, o);
            let report = session.check_fn(u.fn_id, &inputs, exhaustive, &accept);
            match report.violation {
                Some(v) => diag(
                    "SUI0131",
                    Severity::Error,
                    format!("the update of `{event}` in state `{name}` fails on input {}: {}", v.input, v.what),
                    "return only keys listed in `writes`, with values inside their declared ranges; when the input does not apply return {} (a reducer must be total)".into(),
                ),
                None if report.assurance == Assurance::Sampled => diag(
                    "SUI0132",
                    Severity::NeedsReview,
                    format!("the update of `{event}` in state `{name}` was checked on {} sampled inputs, not the whole domain of {}", report.inputs_run, u.reads.join(", ")),
                    "narrow what it reads (fewer or smaller keys), or record a review".into(),
                ),
                None => {}
            }
        }
    }
    out
}

/// The initial value of every derived key: its function applied to the initial context (derived keys that read
/// other derived keys settle in a few passes). Also refreshes the shape rectangles that depend on derived ints.
pub fn apply_derived_initials(m: &mut Machine, session: &Session) {
    let keys: Vec<String> = m.derived.keys().cloned().collect();
    for _ in 0..3 {
        for k in &keys {
            let spec = m.derived[k].clone();
            let mut parts = Vec::new();
            for from in &spec.from {
                let v = if let Some(i) = m.ints.get(from) {
                    format!("{}", i.initial)
                } else if let Some(c) = m.choices.get(from) {
                    json_str(&c.initial)
                } else {
                    json_str(m.context.get(from).map_or("", String::as_str))
                };
                parts.push(format!("{}:{v}", json_str(from)));
            }
            let Ok(o) = session.call(spec.fn_id, &format!("[{{{}}}]", parts.join(","))) else {
                continue;
            };
            if let Some((lo, hi)) = spec.range {
                if let Ok(n) = o.parse::<f64>() {
                    if n.fract() == 0.0 && n >= lo && n <= hi {
                        if let Some(i) = m.ints.get_mut(k) {
                            i.initial = n;
                        }
                    }
                }
            } else {
                let v = o.trim_matches('"').to_string();
                if spec.options.contains(&v) {
                    m.context.insert(k.clone(), v.clone());
                    if let Some(c) = m.choices.get_mut(k) {
                        c.initial = v;
                    }
                }
            }
        }
    }
    crate::model::refresh_shapes(m);
}

/// SUI0166 / SUI0167 / SUI0131: the declaration of persisted keys, and that every migration, run on the recorded old
/// snapshots, produces only persisted keys with values inside their declared domains (SUI-SPEC-M-STORAGE).
pub fn check_storage(file: &str, source: &str, m: &Machine, session: &Session) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let Some(sp) = &m.storage else { return out };
    let loc = locate(file, source, m.offset);
    let mut diag = |code: &str, severity: Severity, message: String, help: String| {
        out.push(Diagnostic {
            code: code.into(),
            severity,
            message,
            location: loc.clone(),
            expected: None,
            found: None,
            help: Some(help),
            repro_path: vec![],
        });
    };
    if sp.keys.is_empty() || sp.version == 0 {
        diag(
            "SUI0166",
            Severity::Error,
            format!(
                "storage `{}` needs at least one key and a version of 1 or more",
                sp.name
            ),
            "storage: { name: \"prefs\", keys: [\"zoom\"], version: 1 }".into(),
        );
    }
    for k in &sp.keys {
        let declared = m.ints.contains_key(k)
            || m.choices.contains_key(k)
            || m.strings.contains_key(k)
            || m.context.contains_key(k);
        if m.derived.contains_key(k) || m.resources.contains_key(k) || m.environment.contains(k) {
            diag(
                "SUI0166",
                Severity::Error,
                format!("storage `{}` persists `{k}`, which is computed or owned by the environment", sp.name),
                "persist the keys it is computed from; derived and environment values come back by themselves".into(),
            );
        } else if !declared {
            diag(
                "SUI0166",
                Severity::Error,
                format!(
                    "storage `{}` persists `{k}`, which is not declared in `context`",
                    sp.name
                ),
                "declare the key (t.int, t.choice, t.text) or remove it from `keys`".into(),
            );
        }
    }
    if let Some(s) = &sp.status {
        match m.choices.get(s) {
            Some(c) if c.options.iter().any(|o| o == "ok") && c.options.iter().any(|o| o == "failed") => {}
            _ => diag(
                "SUI0166",
                Severity::Error,
                format!("storage `{}`: `status` is `{s}`, which must be a choice with the options ok and failed", sp.name),
                format!("declare {s}: t.choice({{ value: \"ok\", options: [\"ok\", \"failed\"] }})"),
            ),
        }
    }
    // data written by an older version must be migrated (or the author says it is discarded)
    if !sp.discard_older {
        for v in 1..sp.version {
            if !sp.migrations.iter().any(|mg| mg.from == v) {
                diag(
                    "SUI0167",
                    Severity::Error,
                    format!("storage `{}` is at version {} but nothing migrates data written by version {v}: users' saved values would be lost", sp.name, sp.version),
                    format!("add migrate: [{{ from: {v}, samples: [<a recorded old snapshot>], fn: fn((old) => ({{ ... }})) }}] or declare discardOlder: true"),
                );
            }
        }
    }
    for mg in &sp.migrations {
        if mg.samples.is_empty() {
            diag(
                "SUI0167",
                Severity::Error,
                format!("the migration from version {} of storage `{}` has no samples, so it cannot be verified", mg.from, sp.name),
                "add `samples`: recorded snapshots of what that version really wrote".into(),
            );
            continue;
        }
        let inputs: Vec<String> = mg.samples.iter().map(|s| format!("[{s}]")).collect();
        let accept = |_: &str, o: &str| -> Option<String> {
            let v: serde_json::Value = serde_json::from_str(o).ok()?;
            let Some(patch) = v.as_object() else {
                return Some("a migration returns an object of new values".into());
            };
            for (k, val) in patch {
                if !sp.keys.contains(k) {
                    return Some(format!("it returned `{k}`, which storage does not persist"));
                }
                if let Some(why) = value_problem(m, k, val) {
                    return Some(format!("`{k}`: {why}"));
                }
            }
            None
        };
        let report = session.check_fn(mg.fn_id, &inputs, true, &accept);
        if let Some(v) = report.violation {
            diag(
                "SUI0131",
                Severity::Error,
                format!("the migration from version {} of storage `{}` fails on the sample {}: {}", mg.from, sp.name, v.input, v.what),
                "return only persisted keys with values inside their declared domains; keep what cannot be converted out of the patch".into(),
            );
        }
    }
    out
}

/// SUI0123 / SUI0131 / SUI0132: the reducer of every message kind of every socket (SUI-SPEC-M-SOCKET) is run over the
/// domain of the keys it reads times the domain of the payload it receives, with the same acceptance as `update`.
pub fn check_sockets(file: &str, source: &str, m: &Machine, session: &Session) -> Vec<Diagnostic> {
    use crate::model::Payload;
    let mut out = Vec::new();
    for (name, sp) in &m.sockets {
        for (kind, msg) in &sp.messages {
            let u = &msg.update;
            let loc = locate(file, source, m.offset);
            let mut diag = |code: &str, severity: Severity, message: String, help: String| {
                out.push(Diagnostic {
                    code: code.into(),
                    severity,
                    message,
                    location: loc.clone(),
                    expected: None,
                    found: None,
                    help: Some(help),
                    repro_path: vec![format!("socket: {name}"), format!("message: {kind}")],
                });
            };
            let mut bad = false;
            for k in &u.writes {
                if m.derived.contains_key(k)
                    || m.resources.contains_key(k)
                    || m.environment.contains(k)
                {
                    diag(
                        "SUI0123",
                        Severity::Error,
                        format!("the message `{kind}` of socket `{name}` writes `{k}`, which is computed or owned by the environment"),
                        "write the keys it is computed from instead".into(),
                    );
                    bad = true;
                } else if !(m.context.contains_key(k) || m.ints.contains_key(k)) {
                    diag(
                        "SUI0123",
                        Severity::Error,
                        format!("the message `{kind}` of socket `{name}` writes `{k}`, which is not declared in `context`"),
                        "declare the key (t.int, t.choice, t.text) or remove it from `writes`".into(),
                    );
                    bad = true;
                }
            }
            if bad {
                continue;
            }
            let (base, mut exhaustive) = match domain_inputs(m, &u.reads) {
                Ok(x) => x,
                Err(k) => {
                    diag(
                        "SUI0123",
                        Severity::Error,
                        format!("the message `{kind}` of socket `{name}` reads `{k}`, which is not declared in `context`"),
                        "declare the key or remove it from `reads`".into(),
                    );
                    continue;
                }
            };
            let payloads: Vec<String> = match &msg.payload {
                None => vec!["null".into()],
                Some(Payload::Int(lo, hi)) => {
                    let (lo, hi) = (lo.ceil() as i64, hi.floor() as i64);
                    if hi - lo < 64 {
                        (lo..=hi).map(|n| n.to_string()).collect()
                    } else {
                        exhaustive = false;
                        let mut v = vec![lo, hi, (lo + hi) / 2, lo + 1, hi - 1];
                        v.sort_unstable();
                        v.dedup();
                        v.iter().map(|n| n.to_string()).collect()
                    }
                }
                Some(Payload::Choice(opts)) => opts.iter().map(|o| json_str(o)).collect(),
                Some(Payload::Text(max)) => {
                    exhaustive = false;
                    text_samples((*max).min(64.0) as usize)
                        .iter()
                        .map(|s| json_str(s))
                        .collect()
                }
            };
            let mut inputs: Vec<String> = base
                .iter()
                .flat_map(|b| {
                    let head = b.strip_suffix(']').unwrap_or(b).to_string();
                    payloads.iter().map(move |a| format!("{head},{a}]"))
                })
                .collect();
            if inputs.len() > MAX_INPUTS {
                exhaustive = false;
                let stride = inputs.len().div_ceil(MAX_INPUTS);
                inputs = inputs.into_iter().step_by(stride).collect();
            }
            let accept = |_: &str, o: &str| patch_problem(m, &u.writes, u.distinct, o);
            let report = session.check_fn(u.fn_id, &inputs, exhaustive, &accept);
            match report.violation {
                Some(v) => diag(
                    "SUI0131",
                    Severity::Error,
                    format!("the message `{kind}` of socket `{name}` fails on input {}: {}", v.input, v.what),
                    "return only keys listed in `writes`, with values inside their declared ranges; a message that does not apply must return {} (a reducer must be total)".into(),
                ),
                None if report.assurance == Assurance::Sampled => diag(
                    "SUI0132",
                    Severity::NeedsReview,
                    format!("the message `{kind}` of socket `{name}` was checked on {} sampled inputs, not the whole domain", report.inputs_run),
                    "narrow the payload or what it reads, or record a review".into(),
                ),
                None => {}
            }
        }
    }
    out
}
