//! Conversion of statically evaluated `machine({...})` values into the checker's model
//! (SUI-SPEC-M-EXTRACT). Evaluation itself lives in `eval.rs`.

use crate::value::unsupported;
pub use crate::value::{Unsupported, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Most int values enumerated per text; more is SUI0124.
const MAX_INT_VALUES: i64 = 256;

/// Context keys one part of a text reads.
fn part_keys_of(p: &Part) -> Vec<String> {
    match p {
        Part::Lit(_) => vec![],
        Part::Val { key, .. } | Part::Lookup { key, .. } => vec![key.clone()],
        Part::Sum { terms, .. } => terms.iter().map(|(k, _)| k.clone()).collect(),
        Part::Count { keys, .. } => keys.clone(),
    }
}

/// Values a key can take when a text is rendered for every combination.
fn domain(
    key: &str,
    ints: &BTreeMap<String, IntSpec>,
    choices: &BTreeMap<String, ChoiceSpec>,
) -> Vec<String> {
    if let Some(i) = ints.get(key) {
        ((i.min as i64)..=(i.max as i64))
            .map(|v| v.to_string())
            .collect()
    } else if let Some(c) = choices.get(key) {
        c.options.clone()
    } else {
        // plain string key used only through `count`: empty or non-empty is all that matters
        vec![String::new(), "on".to_string()]
    }
}

/// Render the parts of a context-dependent text for one assignment of values.
fn render_parts(
    parts: &[Part],
    values: &BTreeMap<String, String>,
    ints: &BTreeMap<String, IntSpec>,
) -> String {
    let num = |k: &String| values[k].parse::<f64>().unwrap_or(0.0);
    parts
        .iter()
        .map(|p| match p {
            Part::Lit(s) => s.clone(),
            Part::Val {
                key,
                times,
                plus,
                div,
            } if ints.contains_key(key) => {
                format!("{}", ((num(key) * times / div + 0.5).floor() + plus) as i64)
            }
            Part::Val { key, .. } => values[key].clone(),
            Part::Lookup { key, map } => map.get(&values[key]).cloned().unwrap_or_default(),
            Part::Sum { terms, plus } => {
                let t: f64 = terms.iter().map(|(k, x)| num(k) * x).sum();
                format!("{}", (t + plus) as i64)
            }
            Part::Count { keys, empty } => {
                let n = keys
                    .iter()
                    .filter(|k| values[*k].is_empty() == *empty)
                    .count();
                format!("{n}")
            }
        })
        .collect()
}

/// For texts with context-dependent parts: set `label` to the widest rendering over every reachable
/// combination of int values, choice options and on/off keys (so the usual width checks apply), or
/// record why that is impossible.
/// Recompute the rectangles of all shapes after the initial values of derived ints are known.
pub fn refresh_shapes(m: &mut Machine) {
    let ints = m.ints.clone();
    for st in m.states.values_mut() {
        resolve_shapes(&mut st.view, &ints);
    }
}

/// Resolve every shape's rectangle at the initial values of the int keys it is bound to.
fn resolve_shapes(n: &mut Node, ints: &BTreeMap<String, IntSpec>) {
    if let Some(cv) = &mut n.canvas_view {
        let init = |k: &Option<String>, d: f64| {
            k.as_ref()
                .and_then(|k| ints.get(k))
                .map_or(d, |i| i.initial)
        };
        cv.zoom0 = init(&cv.zoom, 100.0);
        cv.pan0 = (init(&cv.pan_x, 0.0), init(&cv.pan_y, 0.0));
    }
    if let Some(s) = &n.shape {
        let at = |d: &Dim| match d {
            Dim::Const(v) => *v,
            Dim::Key(k) => ints.get(k).map_or(0.0, |i| i.initial),
        };
        n.shape_rect = Some((at(&s.x), at(&s.y), at(&s.w), at(&s.h)));
    }
    for c in &mut n.children {
        resolve_shapes(c, ints);
    }
}

fn widen_texts(
    n: &mut Node,
    ints: &BTreeMap<String, IntSpec>,
    choices: &BTreeMap<String, ChoiceSpec>,
    strings: &BTreeMap<String, StringSpec>,
) {
    // a bounded text shown as is: lay it out at its worst case (SUI-SPEC-M-TEXT-POLICY)
    if matches!(n.kind, Kind::Text | Kind::Button) && !n.parts.is_empty() {
        let mut lowered = false;
        for p in &mut n.parts {
            if let Part::Val {
                key,
                times,
                plus,
                div,
            } = p
            {
                if *times == 1.0 && *plus == 0.0 && *div == 1.0 {
                    if let Some(spec) = strings.get(key) {
                        let ch = if spec.narrow { "W" } else { "\u{5168}" };
                        *p = Part::Lit(ch.repeat(spec.max_len.max(0.0) as usize));
                        lowered = true;
                    }
                }
            }
        }
        if lowered {
            n.data_text = true;
            if n.parts.iter().all(|p| matches!(p, Part::Lit(_))) {
                n.label = n
                    .parts
                    .iter()
                    .map(|p| match p {
                        Part::Lit(s) => s.as_str(),
                        _ => "",
                    })
                    .collect();
                n.parts.clear();
            }
        }
    }
    if matches!(n.kind, Kind::Text | Kind::Button) && !n.parts.is_empty() {
        let mut keys: Vec<String> = Vec::new();
        let mut problem = None;
        for p in &n.parts {
            match p {
                Part::Lit(_) => {}
                Part::Lookup { key, map } => {
                    keys.push(key.clone());
                    match choices.get(key) {
                        None => {
                            problem =
                                Some(format!("`map` needs `{key}` to be a choice in `context`"))
                        }
                        Some(c) => {
                            if let Some(o) = c.options.iter().find(|o| !map.contains_key(*o)) {
                                problem = Some(format!(
                                    "`map` of `{key}` has no entry for the option `{o}`"
                                ));
                            }
                        }
                    }
                }
                Part::Val {
                    key,
                    times,
                    plus,
                    div,
                } => {
                    keys.push(key.clone());
                    if *div == 0.0 || div.fract() != 0.0 {
                        problem = Some("`div` must be a non-zero integer".to_string());
                    }
                    if !ints.contains_key(key) && !choices.contains_key(key) {
                        problem = Some(format!("`{key}` is not an int or choice in `context`"));
                    } else if ints.contains_key(key)
                        && (times.fract() != 0.0 || plus.fract() != 0.0)
                    {
                        problem = Some("`times` and `plus` must be integers".to_string());
                    } else if choices.contains_key(key)
                        && (*times != 1.0 || *plus != 0.0 || *div != 1.0)
                    {
                        problem = Some("a choice is shown as is: no `times`/`plus`".to_string());
                    }
                }
                Part::Sum { terms, plus } => {
                    for (k, x) in terms {
                        keys.push(k.clone());
                        if !ints.contains_key(k) {
                            problem = Some(format!("`{k}` in `terms` is not an int in `context`"));
                        } else if x.fract() != 0.0 {
                            problem = Some("`times` must be an integer".to_string());
                        }
                    }
                    if plus.fract() != 0.0 {
                        problem = Some("`plus` must be an integer".to_string());
                    }
                }
                Part::Count { keys: ks, .. } => {
                    for k in ks {
                        keys.push(k.clone());
                        if ints.contains_key(k) || choices.contains_key(k) {
                            problem = Some(format!("`count` needs plain string keys (toggles, inputs); `{k}` is an int or choice"));
                        }
                    }
                }
            }
        }
        keys.sort();
        keys.dedup();
        if n.wrap {
            problem = Some("context-dependent text cannot `wrap`".to_string());
        } else if n.cols.is_none() {
            problem = Some("context-dependent text needs a fixed `cols` width".to_string());
        }
        if problem.is_none() {
            // Parts that share no key are independent: the widest text is each group's widest part
            // rendering side by side (exact), so only coupled parts are enumerated together.
            let part_keys: Vec<Vec<String>> = n.parts.iter().map(part_keys_of).collect();
            let np = n.parts.len();
            let mut group: Vec<usize> = (0..np).collect();
            fn find(g: &[usize], mut i: usize) -> usize {
                while g[i] != i {
                    i = g[i];
                }
                i
            }
            for i in 0..np {
                for j in (i + 1)..np {
                    if part_keys[i].iter().any(|k| part_keys[j].contains(k)) {
                        let (ri, rj) = (find(&group, i), find(&group, j));
                        group[rj] = ri;
                    }
                }
            }
            let mut rendered: Vec<String> = n
                .parts
                .iter()
                .map(|p| match p {
                    Part::Lit(s) => s.clone(),
                    _ => String::new(),
                })
                .collect();
            let roots: BTreeSet<usize> = (0..np)
                .filter(|i| !part_keys[*i].is_empty())
                .map(|i| find(&group, i))
                .collect();
            'groups: for root in roots {
                let members: Vec<usize> = (0..np).filter(|i| find(&group, *i) == root).collect();
                let mut gkeys: Vec<String> =
                    members.iter().flat_map(|i| part_keys[*i].clone()).collect();
                gkeys.sort();
                gkeys.dedup();
                let lists: Vec<Vec<String>> = gkeys
                    .iter()
                    .map(|k| match ints.get(k) {
                        // one int with a wide range: its printed width only changes where the digit
                        // count changes, so the ends and the powers of ten (and their neighbours) are exact
                        Some(i) if gkeys.len() == 1 && (i.max - i.min) as i64 >= MAX_INT_VALUES => {
                            let (lo, hi) = (i.min as i64, i.max as i64);
                            let mut v = vec![lo, hi, i.initial as i64, 0];
                            let mut p = 1i64;
                            for _ in 0..15 {
                                for b in [p - 1, p, -(p - 1), -p] {
                                    v.push(b);
                                }
                                p = p.saturating_mul(10);
                            }
                            v.retain(|x| (lo..=hi).contains(x));
                            v.sort_unstable();
                            v.dedup();
                            v.iter().map(|x| x.to_string()).collect()
                        }
                        _ => domain(k, ints, choices),
                    })
                    .collect();
                let total: i64 = lists
                    .iter()
                    .map(|l| l.len().max(1) as i64)
                    .try_fold(1i64, |a, c| a.checked_mul(c))
                    .unwrap_or(i64::MAX);
                if total > MAX_INT_VALUES {
                    // one sum over several wide ints: its printed width only changes at digit-count
                    // boundaries inside [lowest, highest] possible sum; treating every integer in that
                    // interval as reachable can only over-report the width (conservative)
                    if let [only] = members.as_slice() {
                        if let Part::Sum { terms, plus } = &n.parts[*only] {
                            let (mut lo, mut hi) = (*plus, *plus);
                            for (k, x) in terms {
                                let i = &ints[k];
                                let (a, b) = (i.min * x, i.max * x);
                                lo += a.min(b);
                                hi += a.max(b);
                            }
                            let (lo, hi) = (lo as i64, hi as i64);
                            let mut v = vec![lo, hi, 0];
                            let mut p = 1i64;
                            for _ in 0..15 {
                                for b in [p - 1, p, -(p - 1), -p] {
                                    v.push(b);
                                }
                                p = p.saturating_mul(10);
                            }
                            v.retain(|x| (lo..=hi).contains(x));
                            rendered[*only] = v
                                .iter()
                                .map(|x| x.to_string())
                                .max_by(|a, b| {
                                    crate::machine_check::cells(a)
                                        .total_cmp(&crate::machine_check::cells(b))
                                })
                                .unwrap_or_default();
                            continue 'groups;
                        }
                    }
                    problem = Some(format!(
                        "values that depend on each other ({}) have {total} combinations; at most {MAX_INT_VALUES} are checked",
                        gkeys.join(", ")
                    ));
                    break 'groups;
                }
                let mut cur = vec![0usize; gkeys.len()];
                let mut best_w = -1.0;
                'all: loop {
                    let assign: BTreeMap<String, String> = gkeys
                        .iter()
                        .zip(&cur)
                        .enumerate()
                        .map(|(i, (k, j))| (k.clone(), lists[i][*j].clone()))
                        .collect();
                    let texts: Vec<String> = members
                        .iter()
                        .map(|i| render_parts(std::slice::from_ref(&n.parts[*i]), &assign, ints))
                        .collect();
                    let w: f64 = texts.iter().map(|t| crate::machine_check::cells(t)).sum();
                    if w > best_w {
                        best_w = w;
                        for (m, t) in members.iter().zip(texts) {
                            rendered[*m] = t;
                        }
                    }
                    let mut i = cur.len();
                    loop {
                        if i == 0 {
                            break 'all;
                        }
                        i -= 1;
                        cur[i] += 1;
                        if cur[i] < lists[i].len() {
                            break;
                        }
                        cur[i] = 0;
                    }
                }
            }
            if problem.is_none() {
                n.label = rendered.concat();
            }
        }
        n.parts_problem = problem;
    }
    for c in &mut n.children {
        widen_texts(c, ints, choices, strings);
    }
}

/// A closed set of string values (an enum) in `context`, changed by `set` (SUI-SPEC-M-CHOICE).
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasView {
    /// The size of the content (the space shapes live in); the node's own width and height are the window onto it.
    pub content_w: f64,
    pub content_h: f64,
    /// Int keys: zoom in percent, and the content point shown at the window's top-left corner.
    pub zoom: Option<String>,
    pub pan_x: Option<String>,
    pub pan_y: Option<String>,
    /// The initial zoom (percent) and pan, resolved from the ints (layouts start there).
    pub zoom0: f64,
    pub pan0: (f64, f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Dim {
    Const(f64),
    /// An int key of the context: the value moves with the context (dragging, a property panel).
    Key(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShapeSpec {
    /// rect | ellipse | label
    pub form: String,
    pub x: Dim,
    pub y: Dim,
    pub w: Dim,
    pub h: Dim,
    /// Palette token of a fixed fill.
    pub fill: Option<String>,
    /// A choice key whose value is the palette token to fill with.
    pub fill_by: Option<String>,
    /// The user can drag it: x and y are int keys and move with the pointer.
    pub draggable: bool,
    /// The int keys the pointer moves while dragging (default: the shape's own x and y keys).
    pub drag_x: Option<String>,
    pub drag_y: Option<String>,
    /// Pixels per step of the dragged int keys (snap to a grid); default 1.
    pub drag_unit: f64,
    /// Event sent when a drag starts (the pointer goes down on the shape).
    pub on_grab: Option<String>,
    /// Event sent when a drag ends.
    pub on_moved: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IslandSpec {
    /// What kind of component it is ("map", "chart", ...): free text for the trust report.
    pub component: String,
    /// ARIA role announced for the island.
    pub role: String,
    /// Events the island sends to the machine; each must be handled by the state that shows it.
    pub events: Vec<String>,
    /// The contract test that exercises the island in a browser, if any.
    pub tested: Option<String>,
}

/// A value as canonical JSON text (sorted keys, no spaces).
pub fn json_of(v: &Value) -> String {
    match v {
        Value::Str(s) => {
            let mut o = String::from("\"");
            for c in s.chars() {
                match c {
                    '"' => o.push_str("\\\""),
                    '\\' => o.push_str("\\\\"),
                    '\n' => o.push_str("\\n"),
                    c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                    c => o.push(c),
                }
            }
            o.push('"');
            o
        }
        Value::Num(n) => format!("{n}"),
        Value::Bool(b) => b.to_string(),
        Value::Undef => "null".into(),
        Value::Arr(xs) => format!("[{}]", xs.iter().map(json_of).collect::<Vec<_>>().join(",")),
        Value::Obj(_, m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, v)| format!("{}:{}", json_of(&Value::Str(k.clone())), json_of(v)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardSpec {
    /// Context keys the guard reads (environment keys such as a role, or the route's own params).
    pub reads: Vec<String>,
    pub fn_id: u32,
    /// Where to go when the guard says no: the path of another route.
    pub otherwise: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Migration {
    /// The stored version this migrates from (to the next one).
    pub from: u32,
    /// Recorded old snapshots (JSON objects of the old keys): the domain the migration is verified on.
    pub samples: Vec<String>,
    pub fn_id: u32,
}

/// The one value a socket message carries, with its declared domain (SUI-SPEC-M-SOCKET).
#[derive(Debug, Clone, PartialEq)]
pub enum Payload {
    Int(f64, f64),
    Choice(Vec<String>),
    Text(f64),
}

/// One kind of message a socket may deliver: its payload and the reducer that applies it.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageSpec {
    pub payload: Option<Payload>,
    pub update: UpdateSpec,
}

/// A live connection owned by the environment (SUI-SPEC-M-SOCKET).
#[derive(Debug, Clone, PartialEq)]
pub struct SocketSpec {
    /// The event that starts the connection.
    pub open: Option<String>,
    /// Declared upper bound on reconnection attempts after a drop.
    pub retry_max: Option<f64>,
    pub messages: BTreeMap<String, MessageSpec>,
}

impl SocketSpec {
    /// Every value the connection can have.
    pub const STATES: [&'static str; 6] = [
        "idle",
        "connecting",
        "open",
        "reconnecting",
        "closed",
        "failed",
    ];
    /// The values every view that shows the socket must render (`idle` may be blank).
    pub const RENDERED: [&'static str; 5] =
        ["connecting", "open", "reconnecting", "closed", "failed"];
}

/// A file the user picks, judged by what the host reports about it (SUI-SPEC-M-FILE).
#[derive(Debug, Clone, PartialEq)]
pub struct FileSpec {
    /// The event that asks the host to open the file picker.
    pub pick: Option<String>,
    /// Accepted media types: `image/png`, or `image/*`.
    pub accept: Vec<String>,
    /// Largest accepted size in kilobytes.
    pub max_kb: Option<f64>,
}

impl FileSpec {
    /// Every value the pick can have.
    pub const STATES: [&'static str; 4] = ["idle", "ready", "rejected.type", "rejected.size"];
    /// The values every view that shows the pick must render (`idle` may be blank).
    pub const RENDERED: [&'static str; 3] = ["ready", "rejected.type", "rejected.size"];
    /// Is `mime` a media type of the right shape (`type/subtype`, or `type/*`)?
    pub fn well_formed(mime: &str) -> bool {
        match mime.split_once('/') {
            Some((a, b)) => {
                let ok = |s: &str| {
                    !s.is_empty()
                        && s.chars()
                            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
                };
                ok(a) && (b == "*" || ok(b))
            }
            None => false,
        }
    }
    /// What the user's pick becomes: `ready`, or why it is rejected (type is judged before size).
    pub fn verdict(&self, mime: &str, kb: f64) -> &'static str {
        let hit = self.accept.iter().any(|a| match a.strip_suffix("/*") {
            Some(top) => mime
                .split_once('/')
                .is_some_and(|(t, s)| t == top && !s.is_empty()),
            None => a == mime,
        });
        if !hit {
            "rejected.type"
        } else if kb > self.max_kb.unwrap_or(f64::MAX) {
            "rejected.size"
        } else {
            "ready"
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StorageSpec {
    pub name: String,
    pub keys: Vec<String>,
    pub version: u32,
    pub migrations: Vec<Migration>,
    /// Older versions are dropped instead of migrated.
    pub discard_older: bool,
    /// A choice key (ok | failed) the app sets from the outcome of a write.
    pub status: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteDecl {
    pub path: String,
    /// The state it shows; empty for a redirect.
    pub state: String,
    /// Another route path this one sends the user to (SUI-SPEC-M-ROUTE-EXTRAS).
    pub redirect: Option<String>,
    /// The page title while the route is shown (1..=60 characters).
    pub title: Option<String>,
    /// A pure function that decides whether the route may be shown (SUI-SPEC-M-ROUTE-GUARD).
    pub guard: Option<GuardSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResourceSpec {
    /// The event that starts (or restarts) the request.
    pub load: Option<String>,
    /// Declared upper bound on automatic retries.
    pub retry_max: Option<f64>,
    /// What happens to a request that is started while another is in flight (SUI-SPEC-M-RESOURCE-CONCURRENCY).
    pub concurrency: Option<String>,
    /// Failure kinds the contract names (`errors: { unauthorized: { recover: "login" } }`): kind -> the event
    /// that recovers from it (default: `load`). Empty means one generic `error`.
    pub errors: BTreeMap<String, Option<String>>,
    /// The request the host makes: (method, path) (SUI-SPEC-M-MSW).
    pub request: Option<(String, String)>,
    /// What the server answers for each outcome: outcome -> (HTTP status, JSON body as canonical text).
    pub responses: BTreeMap<String, (u32, String)>,
    /// JSON Schema (as canonical JSON text) of the body of an outcome's response (SUI-SPEC-M-SCHEMA).
    pub schemas: BTreeMap<String, String>,
}

impl ResourceSpec {
    /// Every value the resource can have.
    pub fn states(&self) -> Vec<String> {
        let mut v: Vec<String> = ["idle", "loading", "empty", "ok", "timeout"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        v.extend(self.failures());
        v
    }
    /// The failure values: `error`, or `error.<kind>` for each declared kind.
    pub fn failures(&self) -> Vec<String> {
        if self.errors.is_empty() {
            vec!["error".into()]
        } else {
            self.errors.keys().map(|k| format!("error.{k}")).collect()
        }
    }
    /// The values every view that shows the resource must render (`idle` may be blank).
    pub fn rendered(&self) -> Vec<String> {
        let mut v: Vec<String> = ["loading", "empty", "ok", "timeout"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        v.extend(self.failures());
        v
    }
    /// The (value, event) pairs where the user must be able to act: timeout and every failure.
    pub fn recoveries(&self) -> Vec<(String, Option<String>)> {
        let mut v = vec![("timeout".to_string(), self.load.clone())];
        if self.errors.is_empty() {
            v.push(("error".into(), self.load.clone()));
        } else {
            for (k, r) in &self.errors {
                v.push((
                    format!("error.{k}"),
                    r.clone().or_else(|| self.load.clone()),
                ));
            }
        }
        v
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DerivedSpec {
    /// Context keys the function reads.
    pub from: Vec<String>,
    /// The closed set of values it may return; the key behaves like a choice.
    pub options: Vec<String>,
    /// For a derived int: the declared range its function stays inside (then `options` is empty).
    pub range: Option<(f64, f64)>,
    /// Id of the registered pure function (`fn:<id>`), called with the object of the `from` keys.
    pub fn_id: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StringSpec {
    pub initial: String,
    pub max_len: f64,
    /// Only single-width characters are accepted, so the worst case is one cell per character.
    pub narrow: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceSpec {
    pub initial: String,
    pub options: Vec<String>,
}

/// What a state guarantees about one context key (SUI-SPEC-M-STATE-INVARIANTS).
#[derive(Debug, Clone, PartialEq)]
pub enum Inv {
    /// An int is within lo..=hi.
    Range(f64, f64),
    /// A choice is one of these options.
    OneOf(Vec<String>),
}

fn parse_invariants(
    w: &BTreeMap<String, Value>,
    at: u32,
) -> Result<BTreeMap<String, Inv>, Unsupported> {
    let mut out = BTreeMap::new();
    for (k, v) in w {
        let inv = match v {
            Value::Num(n) => Inv::Range(*n, *n),
            Value::Str(s) => Inv::OneOf(vec![s.clone()]),
            Value::Arr(items)
                if items.len() == 2 && items.iter().all(|i| matches!(i, Value::Num(_))) =>
            {
                Inv::Range(number(&items[0], at)?, number(&items[1], at)?)
            }
            Value::Arr(items) => Inv::OneOf(
                items
                    .iter()
                    .map(|i| string(i, at))
                    .collect::<Result<_, _>>()?,
            ),
            _ => {
                return unsupported(
                    at,
                    "`with` values are a number, [min, max], a string or an array of strings",
                )
            }
        };
        out.insert(k.clone(), inv);
    }
    Ok(out)
}

/// One branch of a guarded transition: the first whose condition holds wins; the last has none.
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub cond: Option<WhenExpr>,
    pub to: String,
    pub set: BTreeMap<String, String>,
    pub update: Option<UpdateSpec>,
}

/// A whole-store reducer (SUI-SPEC-M-UPDATE): a pure function of the keys it `reads` (and the pressed button's arg)
/// that returns new values for some of the keys it `writes`.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateSpec {
    pub reads: Vec<String>,
    pub writes: Vec<String>,
    /// The values the reducer writes are all different (a permutation stays a permutation).
    pub distinct: bool,
    pub fn_id: u32,
}

/// Named keys a chord may use, in their canonical spelling.
pub const NAMED_KEYS: [&str; 14] = [
    "Enter",
    "Escape",
    "Delete",
    "Backspace",
    "Tab",
    "Space",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Home",
    "End",
    "PageUp",
    "PageDown",
];

/// Canonical form of a keyboard chord: modifiers in the order ctrl, shift, alt, meta, then the key (one character,
/// lower case, or a named key). `Err` says what is wrong.
pub fn normalize_chord(s: &str) -> Result<String, String> {
    let parts: Vec<&str> = s.split('+').collect();
    let (key, mods) = parts.split_last().ok_or("empty chord")?;
    let mut seen = [false; 4];
    for m in mods {
        let i = match m.to_ascii_lowercase().as_str() {
            "ctrl" => 0,
            "shift" => 1,
            "alt" => 2,
            "meta" => 3,
            other => {
                return Err(format!(
                    "`{other}` is not a modifier (ctrl, shift, alt, meta)"
                ))
            }
        };
        if seen[i] {
            return Err(format!("the modifier `{m}` is repeated"));
        }
        seen[i] = true;
    }
    let key = if key.chars().count() == 1 {
        key.to_lowercase()
    } else if let Some(n) = NAMED_KEYS.iter().find(|n| n.eq_ignore_ascii_case(key)) {
        (*n).to_string()
    } else {
        return Err(format!(
            "`{key}` is not a key (one character, or one of {})",
            NAMED_KEYS.join(", ")
        ));
    };
    let mut out = String::new();
    for (i, name) in ["ctrl", "shift", "alt", "meta"].iter().enumerate() {
        if seen[i] {
            out.push_str(name);
            out.push('+');
        }
    }
    out.push_str(&key);
    Ok(out)
}

fn parse_update(u: &BTreeMap<String, Value>, at: u32) -> Result<UpdateSpec, Unsupported> {
    let keys = |name: &str| -> Result<Vec<String>, Unsupported> {
        match field(u, name, at)? {
            Value::Arr(xs) => xs.iter().map(|x| string(x, at)).collect(),
            _ => unsupported(
                at,
                "`reads` and `writes` of an update are arrays of context keys",
            ),
        }
    };
    let fn_id = match u.get("fn") {
        Some(Value::Obj(_, f)) => match f.get("id") {
            Some(Value::Num(n)) => *n as u32,
            _ => return unsupported(at, "an update needs `fn: fn(...)`"),
        },
        _ => return unsupported(at, "an update needs `fn: fn(...)`"),
    };
    Ok(UpdateSpec {
        reads: keys("reads")?,
        writes: keys("writes")?,
        distinct: matches!(u.get("distinct"), Some(Value::Bool(true))),
        fn_id,
    })
}

fn parse_set_ops(
    set: &BTreeMap<String, Value>,
    at: u32,
) -> Result<BTreeMap<String, String>, Unsupported> {
    let mut ops = BTreeMap::new();
    for (k, v) in set {
        let op = match v {
            Value::Num(n) => format!("={n}"),
            Value::Str(s) if s.starts_with(['+', '-']) || s == "$arg" => s.clone(),
            Value::Str(s) => format!("={s}"),
            Value::Obj(_, o) if matches!(o.get("kind"), Some(Value::Str(k)) if k == "fn") => {
                match o.get("id") {
                    Some(Value::Num(n)) => format!("fn:{}", *n as u32),
                    _ => {
                        return unsupported(at, "a function in `set` was not registered with fn()")
                    }
                }
            }
            _ => return unsupported(at, "`set` values must be a number or a string like \"+1\""),
        };
        ops.insert(k.clone(), op);
    }
    Ok(ops)
}

fn parse_branches(items: &[Value], at: u32) -> Result<Vec<Branch>, Unsupported> {
    let mut out = Vec::new();
    for it in items {
        let Value::Obj(_, o) = it else {
            return unsupported(at, "a guarded transition is an array of { if?, to, set? }");
        };
        out.push(Branch {
            cond: match o.get("if") {
                Some(Value::Obj(_, c)) => Some(parse_when(c, at)?),
                Some(_) => return unsupported(at, "`if` must be a condition object"),
                None => None,
            },
            to: string(field(o, "to", at)?, at)?,
            set: match o.get("set") {
                Some(Value::Obj(_, s)) => parse_set_ops(s, at)?,
                _ => BTreeMap::new(),
            },
            update: match o.get("update") {
                Some(Value::Obj(_, u)) => Some(parse_update(u, at)?),
                _ => None,
            },
        });
    }
    if out.is_empty() {
        return unsupported(at, "a guarded transition needs at least one branch");
    }
    Ok(out)
}

/// A bounded integer context value (SUI-SPEC-M-INT-CONTEXT).
#[derive(Debug, Clone, PartialEq)]
pub struct IntSpec {
    pub initial: f64,
    pub min: f64,
    pub max: f64,
}

impl IntSpec {
    pub fn value_out_of_range(&self) -> bool {
        self.initial < self.min || self.initial > self.max
    }
}

/// A parsed `set` operation: add a delta or assign a literal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SetOp {
    Add(f64),
    Assign(f64),
    /// The `arg` of the button that fired the event (SUI-SPEC-M-EVENT-ARG).
    FromArg,
}

/// Parse a normalised op: `+n`/`-n` (delta) or `=n` (assign).
pub fn parse_op(op: &str) -> Option<SetOp> {
    if op == "$arg" {
        return Some(SetOp::FromArg);
    }
    let n: f64 = op.get(1..)?.parse().ok()?;
    match op.chars().next()? {
        '+' => Some(SetOp::Add(n)),
        '-' => Some(SetOp::Add(-n)),
        '=' => Some(SetOp::Assign(n)),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Machine {
    pub offset: u32,
    pub id: String,
    pub initial: String,
    /// Declared context keys (initial string values); inputs bind to these (SUI-SPEC-M-BIND).
    pub context: BTreeMap<String, String>,
    /// Declared bounded integers, changed only by `set` on transitions.
    pub ints: BTreeMap<String, IntSpec>,
    /// Declared enums; their initial values are also in `context`.
    pub choices: BTreeMap<String, ChoiceSpec>,
    /// Declared bounded texts (`t.text({ value, maxLen })`); also in `context` with their initial value.
    pub strings: BTreeMap<String, StringSpec>,
    /// Values computed by a pure function from other keys (`derived`); also in `choices` and `context`.
    pub derived: BTreeMap<String, DerivedSpec>,
    /// Resource keys (SUI-SPEC-M-RESOURCE): choices over `ResourceSpec::states` that the environment owns.
    pub resources: BTreeMap<String, ResourceSpec>,
    /// Live connections (SUI-SPEC-M-SOCKET): environment-owned choices over `SocketSpec::STATES`.
    pub sockets: BTreeMap<String, SocketSpec>,
    /// File picks (SUI-SPEC-M-FILE): environment-owned choices over `FileSpec::STATES`.
    pub files: BTreeMap<String, FileSpec>,
    /// Scripts of what the user and the environment do, with expectations (SUI-SPEC-M-SCENARIO).
    /// Keys the environment owns (connectivity, role, feature flags): choices nothing in the app can set.
    pub environment: std::collections::BTreeSet<String>,
    pub scenarios: Vec<crate::sim::Scenario>,
    /// Context keys that survive a reload, through the host's storage port (SUI-SPEC-M-STORAGE).
    pub storage: Option<StorageSpec>,
    /// URL patterns that lead to states (SUI-SPEC-M-ROUTE): (path, state).
    pub routes: Vec<RouteDecl>,
    /// The state an unknown URL shows.
    pub not_found: Option<String>,
    pub states: BTreeMap<String, State>,
}

/// A request to the host made by a transition, in the order written.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Move keyboard focus to the node with this id in the target state.
    Focus(String),
    /// Put the text of this context key on the clipboard.
    Copy(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub offset: u32,
    /// event -> what the host is asked to do after the transition (SUI-SPEC-M-COMMANDS).
    pub commands: BTreeMap<String, Vec<Command>>,
    pub on: BTreeMap<String, String>,
    /// event -> (int key -> normalised op) applied when the transition fires.
    pub sets: BTreeMap<String, BTreeMap<String, String>>,
    /// event (or `$after`) -> guarded branches; `on`/`sets` hold the last (default) branch.
    pub guards: BTreeMap<String, Vec<Branch>>,
    /// event -> the whole-store reducer of the transition (when it is not guarded).
    pub updates: BTreeMap<String, UpdateSpec>,
    /// Keyboard shortcuts of the state: normalised chord -> event (SUI-SPEC-M-KEYS). A chord that does not parse is
    /// kept as written and reported by the checker.
    pub keys: BTreeMap<String, String>,
    /// `with: { stage: 4 }`: what the state guarantees about ints/choices (restricts the checked variants).
    pub invariants: BTreeMap<String, Inv>,
    /// Declared timeout: after `ms` milliseconds in this state, go to the target (SUI-SPEC-M-AFTER).
    pub after: Option<(f64, String)>,
    pub view: Node,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Stack,
    Row,
    Text,
    Button,
    Input,
    Toggle,
    Select,
    Progress,
    Image,
    Icon,
    Layer,
    /// An existing component trusted through a declared contract (SUI-SPEC-M-ISLAND).
    Island,
    /// A fixed box in which shapes sit at explicit positions (SUI-SPEC-M-CANVAS).
    Canvas,
    /// A rectangle, ellipse or label at an explicit position inside a canvas.
    Shape,
}

/// Part of a text whose content depends on an int (SUI-SPEC-M-INT-TEXT).
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Lit(String),
    /// `key * times + plus`, printed as an integer (an int), or a choice printed as is.
    Val {
        key: String,
        times: f64,
        plus: f64,
        /// `round(key * times / div) + plus` (div defaults to 1; rounds half up).
        div: f64,
    },
    /// The text of a choice's option, looked up in a table (SUI-SPEC-M-VAL-MAP).
    Lookup {
        key: String,
        map: BTreeMap<String, String>,
    },
    /// `sum(key * times) + plus` over several ints (SUI-SPEC-M-VAL-SUM).
    Sum {
        terms: Vec<(String, f64)>,
        plus: f64,
    },
    /// How many of the keys are non-empty (or empty when `empty`), e.g. toggles that are on.
    Count {
        keys: Vec<String>,
        empty: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub offset: u32,
    pub kind: Kind,
    pub id: String,
    pub children: Vec<Node>,
    pub gap: f64,
    /// text content or button label; for a text with `parts` the widest rendering over every int value
    pub label: String,
    pub layer: String,
    pub place: String,
    /// Layer size; `None` means auto-size to content.
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub may_cover: Vec<String>,
    /// `mayCover: "all"`.
    pub cover_all: bool,
    /// Layer draws a backdrop over the whole viewport; implies covering everything.
    pub scrim: bool,
    /// Id of a base-view node the layer hangs off (SUI-SPEC-M-ANCHOR).
    pub anchor: Option<String>,
    /// Where the layer sits relative to its anchor: bottom-start (default), bottom-end, top-start, top-end.
    pub side: String,
    pub padding: f64,
    /// Cross-axis alignment of children: "start" (default), "center" or "end".
    pub align: String,
    /// Input width in display cells.
    pub cols: Option<f64>,
    /// Typography variant of a text: body, heading or caption (SUI-SPEC-M-TYPO).
    pub variant: String,
    /// Text wraps inside a `cols` wide box.
    pub wrap: bool,
    /// Literal and int-dependent pieces of a text (empty for a plain string).
    pub parts: Vec<Part>,
    /// Why the int-dependent text cannot be checked (SUI0124).
    pub parts_problem: Option<String>,
    /// Choices of a `select` (SUI-SPEC-M-SELECT).
    pub options: Vec<String>,
    /// Progress bar value and maximum (SUI-SPEC-M-PROGRESS).
    pub value: Option<f64>,
    pub max: Option<f64>,
    /// stack/row stretches to the available width (SUI-SPEC-M-FILL).
    pub fill: bool,
    /// A root stack as tall as the viewport (SUI-SPEC-M-FILL-HEIGHT).
    pub fill_height: bool,
    /// A stack that is a fixed-height viewport onto taller content (SUI-SPEC-M-SCROLL).
    pub scroll: bool,
    /// The contract of an island.
    pub island: Option<IslandSpec>,
    /// What a shape is and where it sits.
    pub shape: Option<ShapeSpec>,
    /// A shape's (x, y, w, h) at the initial values of the keys it is bound to.
    pub shape_rect: Option<(f64, f64, f64, f64)>,
    /// A canvas whose content is bigger than its window and can be zoomed and panned (SUI-SPEC-M-CANVAS-VIEW).
    pub canvas_view: Option<CanvasView>,
    /// What a text does when data is wider than its `cols`: "clip" or "ellipsis" (SUI-SPEC-M-TEXT-POLICY).
    pub overflow: Option<String>,
    /// The text shows a bounded `t.text` value, laid out at its worst case.
    pub data_text: bool,
    /// Set by `list(...)`: the int key that is the length and the maximum number of items (SUI-SPEC-M-LIST).
    pub list: Option<(String, f64)>,
    /// Row main-axis distribution: start (default), center, end or between.
    pub justify: String,
    /// Event an input sends when edited.
    pub on_input: Option<String>,
    /// Context key an input is bound to.
    pub bind: Option<String>,
    /// Show this node only when context[key] is non-empty (true) or empty (false) (SUI-SPEC-M-WHEN).
    pub when: Option<WhenExpr>,
    /// Palette token of the text colour (text, button label).
    pub color: Option<String>,
    /// Palette token of the background (stack, row, button, layer).
    pub background: Option<String>,
    /// Statechart event a button sends.
    pub on_press: String,
    /// Value a button passes with its event (`set: { key: "$arg" }` reads it).
    pub arg: Option<String>,
    /// Compact button: 8px per cell + 16px wide, 32px high (SUI-SPEC-M-COMPACT).
    pub compact: bool,
    /// Asset name of an `image` or glyph name of an `icon` (SUI-SPEC-M-IMAGE).
    pub asset: Option<String>,
}

fn field<'v>(m: &'v BTreeMap<String, Value>, k: &str, at: u32) -> Result<&'v Value, Unsupported> {
    m.get(k).ok_or(Unsupported {
        offset: at,
        what: format!("missing field `{k}`"),
    })
}

fn string(v: &Value, at: u32) -> Result<String, Unsupported> {
    match v {
        Value::Str(s) => Ok(s.clone()),
        _ => unsupported(at, "expected a string"),
    }
}

fn number(v: &Value, at: u32) -> Result<f64, Unsupported> {
    match v {
        Value::Num(n) => Ok(*n),
        _ => unsupported(at, "expected a number"),
    }
}

/// The parts of a text content array: strings and `val(...)` expressions.
fn parse_parts(items: &[Value], at: u32) -> Result<Vec<Part>, Unsupported> {
    let mut parts = Vec::new();
    for it in items {
        parts.push(match it {
            Value::Str(s) => Part::Lit(s.clone()),
            Value::Obj(_, o) if o.contains_key("terms") => {
                let Some(Value::Arr(ts)) = o.get("terms") else {
                    return unsupported(at, "`terms` must be an array of { key, times? }");
                };
                let mut terms = Vec::new();
                for t in ts {
                    let Value::Obj(_, to) = t else {
                        return unsupported(at, "`terms` must be an array of { key, times? }");
                    };
                    terms.push((
                        string(field(to, "key", at)?, at)?,
                        to.get("times").map_or(Ok(1.0), |v| number(v, at))?,
                    ));
                }
                Part::Sum {
                    terms,
                    plus: o.get("plus").map_or(Ok(0.0), |v| number(v, at))?,
                }
            }
            Value::Obj(_, o) if o.contains_key("count") => {
                let Some(Value::Arr(ks)) = o.get("count") else {
                    return unsupported(at, "`count` must be an array of context keys");
                };
                Part::Count {
                    keys: ks.iter().map(|k| string(k, at)).collect::<Result<_, _>>()?,
                    empty: matches!(o.get("is"), Some(Value::Str(i)) if i == "empty"),
                }
            }
            Value::Obj(_, o) if o.contains_key("map") => {
                let Some(Value::Obj(_, mo)) = o.get("map") else {
                    return unsupported(at, "`map` must be an object of strings");
                };
                Part::Lookup {
                    key: string(field(o, "key", at)?, at)?,
                    map: mo
                        .iter()
                        .map(|(k, v)| Ok((k.clone(), string(v, at)?)))
                        .collect::<Result<_, Unsupported>>()?,
                }
            }
            Value::Obj(_, o) => Part::Val {
                key: string(field(o, "key", at)?, at)?,
                times: o.get("times").map_or(Ok(1.0), |v| number(v, at))?,
                plus: o.get("plus").map_or(Ok(0.0), |v| number(v, at))?,
                div: o.get("div").map_or(Ok(1.0), |v| number(v, at))?,
            },
            _ => {
                return unsupported(
                    at,
                    "text content parts must be strings or val({ key } | { terms } | { count })",
                )
            }
        });
    }
    Ok(parts)
}

/// The properties each view kind accepts (generated from `packages/ui/src/view.ts`; a test keeps them in step).
pub const ALLOWED_PROPS: &[(&str, &[&str])] = &[
    (
        "stack",
        &[
            "align",
            "background",
            "border",
            "children",
            "fill",
            "fillHeight",
            "gap",
            "id",
            "justify",
            "kind",
            "listCount",
            "listMax",
            "padding",
            "radius",
            "scroll",
            "when",
        ],
    ),
    (
        "row",
        &[
            "align",
            "background",
            "border",
            "children",
            "fill",
            "gap",
            "id",
            "justify",
            "kind",
            "padding",
            "radius",
            "when",
        ],
    ),
    (
        "text",
        &[
            "align", "color", "cols", "content", "id", "kind", "overflow", "variant", "when",
            "wrap",
        ],
    ),
    (
        "button",
        &[
            "arg",
            "background",
            "color",
            "cols",
            "id",
            "kind",
            "label",
            "onPress",
            "radius",
            "size",
            "when",
        ],
    ),
    (
        "input",
        &[
            "bind",
            "cols",
            "id",
            "kind",
            "label",
            "onInput",
            "placeholder",
            "when",
        ],
    ),
    (
        "toggle",
        &["bind", "id", "kind", "label", "onToggle", "when"],
    ),
    (
        "select",
        &["bind", "id", "kind", "onSelect", "options", "when"],
    ),
    (
        "progress",
        &["bind", "cols", "id", "kind", "max", "value", "when"],
    ),
    (
        "image",
        &["alt", "asset", "height", "id", "kind", "when", "width"],
    ),
    ("icon", &["id", "kind", "label", "name", "when"]),
    (
        "shape",
        &[
            "arg",
            "children",
            "draggable",
            "fill",
            "fillBy",
            "form",
            "h",
            "id",
            "kind",
            "label",
            "onGrab",
            "onMoved",
            "onPress",
            "w",
            "when",
            "x",
            "y",
        ],
    ),
    (
        "canvas",
        &[
            "children",
            "contentHeight",
            "contentWidth",
            "height",
            "id",
            "kind",
            "label",
            "panX",
            "panY",
            "when",
            "width",
            "zoom",
        ],
    ),
    (
        "island",
        &[
            "component",
            "events",
            "height",
            "id",
            "kind",
            "label",
            "role",
            "tested",
            "when",
            "width",
        ],
    ),
    (
        "layer",
        &[
            "anchor",
            "background",
            "border",
            "children",
            "gap",
            "height",
            "id",
            "kind",
            "layer",
            "mayCover",
            "padding",
            "place",
            "radius",
            "scrim",
            "side",
            "when",
            "width",
        ],
    ),
];

/// Edit distance, for "did you mean".
fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur.push((prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// A property a view kind does not have is an error, not a silent no-op (a typo such as `compact: true` for
/// `size: "compact"` otherwise changes nothing and nobody notices).
fn check_props(kind: &str, m: &BTreeMap<String, Value>, at: u32) -> Result<(), Unsupported> {
    let Some((_, allowed)) = ALLOWED_PROPS.iter().find(|(k, _)| *k == kind) else {
        return Ok(());
    };
    for k in m.keys() {
        if matches!(k.as_str(), "_at" | "__at" | "listCount" | "listMax")
            || allowed.contains(&k.as_str())
        {
            continue;
        }
        let hint = match (kind, k.as_str()) {
            ("button", "compact") => Some("size"),
            _ => allowed
                .iter()
                .copied()
                .filter(|a| edit_distance(a, k) <= 2)
                .min_by_key(|a| edit_distance(a, k)),
        };
        return unsupported(
            at,
            &format!(
                "`{k}` is not a property of {kind}{} (accepted: {})",
                hint.map_or(String::new(), |h| format!(", did you mean `{h}`?")),
                allowed.join(", ")
            ),
        );
    }
    Ok(())
}

fn node(v: &Value) -> Result<Node, Unsupported> {
    let Value::Obj(at, m) = v else {
        return unsupported(0, "view node must be a stack/text/button/layer constructor");
    };
    let at = *at;
    let kind = match string(
        field(m, "kind", at).map_err(|_| Unsupported {
            offset: at,
            what: "view node must be built with stack/text/button/layer".into(),
        })?,
        at,
    )?
    .as_str()
    {
        "stack" => Kind::Stack,
        "text" => Kind::Text,
        "button" => Kind::Button,
        "row" => Kind::Row,
        "input" => Kind::Input,
        "toggle" => Kind::Toggle,
        "select" => Kind::Select,
        "progress" => Kind::Progress,
        "image" => Kind::Image,
        "icon" => Kind::Icon,
        "island" => Kind::Island,
        "canvas" => Kind::Canvas,
        "shape" => Kind::Shape,
        _ => Kind::Layer,
    };
    check_props(
        match kind {
            Kind::Stack => "stack",
            Kind::Row => "row",
            Kind::Text => "text",
            Kind::Button => "button",
            Kind::Input => "input",
            Kind::Toggle => "toggle",
            Kind::Select => "select",
            Kind::Progress => "progress",
            Kind::Image => "image",
            Kind::Icon => "icon",
            Kind::Island => "island",
            Kind::Canvas => "canvas",
            Kind::Shape => "shape",
            Kind::Layer => "layer",
        },
        m,
        at,
    )?;
    let mut n = Node {
        offset: at,
        kind: kind.clone(),
        id: string(field(m, "id", at)?, at)?,
        children: vec![],
        gap: 0.0,
        label: String::new(),
        layer: String::new(),
        place: String::new(),
        width: None,
        height: None,
        may_cover: vec![],
        cover_all: false,
        scrim: false,
        anchor: None,
        side: "bottom-start".into(),
        padding: 0.0,
        align: "start".into(),
        cols: None,
        variant: "body".into(),
        wrap: false,
        parts: vec![],
        parts_problem: None,
        options: vec![],
        value: None,
        max: None,
        fill: false,
        fill_height: false,
        scroll: false,
        island: None,
        shape: None,
        shape_rect: None,
        canvas_view: None,
        overflow: None,
        data_text: false,
        list: None,
        justify: "start".into(),
        on_input: None,
        bind: None,
        when: None,
        color: None,
        background: None,
        on_press: String::new(),
        arg: None,
        compact: false,
        asset: None,
    };
    if let (Some(Value::Str(k)), Some(Value::Num(mx))) = (m.get("listCount"), m.get("listMax")) {
        n.list = Some((k.clone(), *mx));
    }
    if matches!(
        kind,
        Kind::Stack | Kind::Row | Kind::Layer | Kind::Canvas | Kind::Shape
    ) {
        if let Some(Value::Arr(items)) = m.get("children") {
            n.children = items.iter().map(node).collect::<Result<_, _>>()?;
        }
    }
    match kind {
        Kind::Stack | Kind::Row => {
            n.gap = number(field(m, "gap", at)?, at)?;
            if let Some(v) = m.get("padding") {
                n.padding = number(v, at)?;
            }
            if let Some(Value::Bool(b)) = m.get("fill") {
                n.fill = *b;
            }
            if let Some(Value::Bool(b)) = m.get("fillHeight") {
                if kind != Kind::Stack {
                    return unsupported(at, "`fillHeight` is for stacks");
                }
                n.fill_height = *b;
            }
            if let Some(v) = m.get("scroll") {
                if kind != Kind::Stack {
                    return unsupported(at, "`scroll` is for stacks");
                }
                let h = number(v, at)?;
                if h <= 0.0 {
                    return unsupported(
                        at,
                        "`scroll` is the viewport height in px and must be positive",
                    );
                }
                n.scroll = true;
                n.height = Some(h);
            }
            if let Some(v) = m.get("justify") {
                n.justify = string(v, at)?;
                if !matches!(n.justify.as_str(), "start" | "center" | "end" | "between") {
                    return unsupported(at, "`justify` must be start, center, end or between");
                }
            }
            if let Some(v) = m.get("align") {
                n.align = string(v, at)?;
                if !matches!(n.align.as_str(), "start" | "center" | "end") {
                    return unsupported(at, "`align` must be start, center or end");
                }
            }
        }
        Kind::Image => {
            n.asset = Some(string(field(m, "asset", at)?, at)?);
            n.label = string(field(m, "alt", at)?, at)?;
            n.width = Some(number(field(m, "width", at)?, at)?);
            n.height = Some(number(field(m, "height", at)?, at)?);
        }
        Kind::Canvas => {
            n.width = Some(number(field(m, "width", at)?, at)?);
            n.height = Some(number(field(m, "height", at)?, at)?);
            if let Some(v) = m.get("label") {
                n.label = string(v, at)?;
            }
            let key = |name: &str| -> Result<Option<String>, Unsupported> {
                match m.get(name) {
                    Some(Value::Obj(_, o)) => Ok(Some(string(field(o, "key", at)?, at)?)),
                    Some(_) => unsupported(at, "zoom, panX and panY are { key: intKey }"),
                    None => Ok(None),
                }
            };
            n.canvas_view = Some(CanvasView {
                content_w: match m.get("contentWidth") {
                    Some(v) => number(v, at)?,
                    None => n.width.unwrap_or(0.0),
                },
                content_h: match m.get("contentHeight") {
                    Some(v) => number(v, at)?,
                    None => n.height.unwrap_or(0.0),
                },
                zoom: key("zoom")?,
                pan_x: key("panX")?,
                pan_y: key("panY")?,
                zoom0: 100.0,
                pan0: (0.0, 0.0),
            });
        }
        Kind::Shape => {
            let dim = |name: &str| -> Result<Dim, Unsupported> {
                match field(m, name, at)? {
                    Value::Num(v) => Ok(Dim::Const(*v)),
                    Value::Obj(_, o) => Ok(Dim::Key(string(field(o, "key", at)?, at)?)),
                    _ => unsupported(
                        at,
                        "a shape's x, y, w and h are numbers or { key: \"intKey\" }",
                    ),
                }
            };
            let form = match m.get("form") {
                Some(v) => string(v, at)?,
                None => "rect".into(),
            };
            if !matches!(form.as_str(), "rect" | "ellipse" | "label" | "group") {
                return unsupported(at, "`form` must be rect, ellipse, label or group");
            }
            match m.get("label") {
                Some(Value::Arr(items)) => n.parts = parse_parts(items, at)?,
                Some(v) => n.label = string(v, at)?,
                None => {}
            }
            if let Some(v) = m.get("onPress") {
                n.on_press = string(v, at)?;
            }
            if let Some(v) = m.get("arg") {
                n.arg = Some(match v {
                    Value::Num(x) => format!("{x}"),
                    other => string(other, at)?,
                });
            }
            n.shape = Some(ShapeSpec {
                form,
                x: dim("x")?,
                y: dim("y")?,
                w: dim("w")?,
                h: dim("h")?,
                fill: match m.get("fill") {
                    Some(v) => Some(string(v, at)?),
                    None => None,
                },
                fill_by: match m.get("fillBy") {
                    Some(Value::Obj(_, o)) => Some(string(field(o, "key", at)?, at)?),
                    _ => None,
                },
                draggable: !matches!(m.get("draggable"), None | Some(Value::Bool(false))),
                drag_unit: match m.get("draggable") {
                    Some(Value::Obj(_, d)) => match d.get("unit") {
                        Some(v) => number(v, at)?,
                        None => 1.0,
                    },
                    _ => 1.0,
                },
                on_grab: match m.get("onGrab") {
                    Some(v) => Some(string(v, at)?),
                    None => None,
                },
                drag_x: match m.get("draggable") {
                    Some(Value::Obj(_, d)) => match d.get("x") {
                        Some(v) => Some(string(v, at)?),
                        None => None,
                    },
                    Some(Value::Bool(true)) => match field(m, "x", at)? {
                        Value::Obj(_, o) => Some(string(field(o, "key", at)?, at)?),
                        _ => None,
                    },
                    _ => None,
                },
                drag_y: match m.get("draggable") {
                    Some(Value::Obj(_, d)) => match d.get("y") {
                        Some(v) => Some(string(v, at)?),
                        None => None,
                    },
                    Some(Value::Bool(true)) => match field(m, "y", at)? {
                        Value::Obj(_, o) => Some(string(field(o, "key", at)?, at)?),
                        _ => None,
                    },
                    _ => None,
                },
                on_moved: match m.get("onMoved") {
                    Some(v) => Some(string(v, at)?),
                    None => None,
                },
            });
        }
        Kind::Island => {
            n.width = Some(number(field(m, "width", at)?, at)?);
            n.height = Some(number(field(m, "height", at)?, at)?);
            n.label = string(field(m, "label", at)?, at)?;
            let events = match m.get("events") {
                Some(Value::Arr(xs)) => xs
                    .iter()
                    .map(|x| string(x, at))
                    .collect::<Result<Vec<_>, _>>()?,
                _ => Vec::new(),
            };
            n.island = Some(IslandSpec {
                component: string(field(m, "component", at)?, at)?,
                role: match m.get("role") {
                    Some(v) => string(v, at)?,
                    None => "application".into(),
                },
                events,
                tested: match m.get("tested") {
                    Some(v) => Some(string(v, at)?),
                    None => None,
                },
            });
        }
        Kind::Icon => {
            n.asset = Some(string(field(m, "name", at)?, at)?);
            n.label = string(field(m, "label", at)?, at)?;
        }
        Kind::Progress => {
            if let Some(v) = m.get("value") {
                n.value = Some(number(v, at)?);
            }
            if let Some(v) = m.get("bind") {
                n.bind = Some(string(v, at)?);
            }
            n.max = Some(number(field(m, "max", at)?, at)?);
            if let Some(v) = m.get("cols") {
                n.cols = Some(number(v, at)?);
            }
        }
        Kind::Select => {
            let Value::Arr(items) = field(m, "options", at)? else {
                return unsupported(at, "`options` must be an array of strings");
            };
            n.options = items
                .iter()
                .map(|i| string(i, at))
                .collect::<Result<_, _>>()?;
            n.bind = Some(string(field(m, "bind", at)?, at)?);
            n.on_input = Some(string(field(m, "onSelect", at)?, at)?);
        }
        Kind::Toggle => {
            n.label = string(field(m, "label", at)?, at)?;
            n.bind = Some(string(field(m, "bind", at)?, at)?);
            n.on_input = Some(string(field(m, "onToggle", at)?, at)?);
        }
        Kind::Input => {
            // the accessible name: `label`, else the placeholder (SUI-SPEC-M-A11Y)
            for k in ["label", "placeholder"] {
                if let Some(Value::Str(s)) = m.get(k) {
                    if n.label.is_empty() && !s.is_empty() {
                        n.label = s.clone();
                    }
                }
            }
            if let Some(v) = m.get("cols") {
                n.cols = Some(number(v, at)?);
            }
            if let Some(v) = m.get("onInput") {
                n.on_input = Some(string(v, at)?);
            }
            if let Some(v) = m.get("bind") {
                n.bind = Some(string(v, at)?);
            }
        }
        Kind::Text => {
            match field(m, "content", at)? {
                Value::Arr(items) => {
                    n.parts = parse_parts(items, at)?;
                }
                other => n.label = string(other, at)?,
            }
            if let Some(v) = m.get("cols") {
                n.cols = Some(number(v, at)?);
            }
            if let Some(v) = m.get("variant") {
                n.variant = string(v, at)?;
            }
            if let Some(v) = m.get("overflow") {
                let o = string(v, at)?;
                if o != "clip" && o != "ellipsis" {
                    return unsupported(at, "`overflow` must be \"clip\" or \"ellipsis\"");
                }
                n.overflow = Some(o);
            }
            if let Some(Value::Bool(b)) = m.get("wrap") {
                n.wrap = *b;
            }
        }
        Kind::Button => {
            match field(m, "label", at)? {
                Value::Arr(items) => {
                    // a label made of `val` parts: parse it exactly like a text's content
                    let synth = Value::Obj(
                        at,
                        BTreeMap::from([
                            ("kind".to_string(), Value::Str("text".into())),
                            ("id".to_string(), Value::Str("_".into())),
                            ("content".to_string(), Value::Arr(items.clone())),
                        ]),
                    );
                    n.parts = node(&synth)?.parts;
                }
                other => n.label = string(other, at)?,
            }
            if let Some(v) = m.get("cols") {
                n.cols = Some(number(v, at)?);
            }
            n.on_press = string(field(m, "onPress", at)?, at)?;
            n.compact = match m.get("size") {
                Some(Value::Str(sz)) if sz == "compact" => true,
                Some(Value::Str(sz)) if sz == "regular" => false,
                Some(_) => {
                    return unsupported(at, "button `size` must be \"regular\" or \"compact\"")
                }
                None => false,
            };
            n.arg = match m.get("arg") {
                Some(Value::Num(a)) => Some(format!("{a}")),
                Some(Value::Str(a)) => Some(a.clone()),
                Some(_) => return unsupported(at, "`arg` must be a string or a number"),
                None => None,
            };
        }
        Kind::Layer => {
            n.layer = string(field(m, "layer", at)?, at)?;
            if let Some(v) = m.get("anchor") {
                n.anchor = Some(string(v, at)?);
            }
            if let Some(v) = m.get("side") {
                n.side = string(v, at)?;
            }
            n.place = match (m.get("place"), &n.anchor) {
                (None, Some(_)) => String::new(),
                _ => string(field(m, "place", at)?, at)?,
            };
            if let Some(v) = m.get("width") {
                n.width = Some(number(v, at)?);
            }
            if let Some(v) = m.get("height") {
                n.height = Some(number(v, at)?);
            }
            if let Some(v) = m.get("padding") {
                n.padding = number(v, at)?;
            }
            if let Some(v) = m.get("gap") {
                n.gap = number(v, at)?;
            }
            if let Some(Value::Bool(b)) = m.get("scrim") {
                n.scrim = *b;
            }
            match m.get("mayCover") {
                Some(Value::Arr(ids)) => {
                    n.may_cover = ids
                        .iter()
                        .map(|i| string(i, at))
                        .collect::<Result<_, _>>()?;
                }
                Some(Value::Str(s)) if s == "all" => n.cover_all = true,
                Some(_) => return unsupported(at, "`mayCover` must be an array of ids or \"all\""),
                None => {}
            }
        }
    }
    match m.get("when") {
        Some(Value::Obj(_, w)) => n.when = Some(parse_when(w, at)?),
        Some(_) => return unsupported(at, "`when` must be { key, is } or { all | any | not }"),
        None => {}
    }
    for (key, slot) in [("color", &mut n.color), ("background", &mut n.background)] {
        if let Some(v) = m.get(key) {
            *slot = Some(string(v, at)?);
        }
    }
    Ok(n)
}

pub fn machine_from_value(v: &Value) -> Result<Machine, Unsupported> {
    let Value::Obj(at, m) = v else {
        return unsupported(0, "machine() argument must be an object literal");
    };
    let at = *at;
    let Value::Obj(_, states) = field(m, "states", at)? else {
        return unsupported(at, "`states` must be an object literal");
    };
    let mut out = BTreeMap::new();
    for (name, sv) in states {
        let Value::Obj(sat, sm) = sv else {
            return unsupported(at, "a state must be an object literal");
        };
        let mut on = BTreeMap::new();
        let mut sets: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut guards: BTreeMap<String, Vec<Branch>> = BTreeMap::new();
        let mut updates: BTreeMap<String, UpdateSpec> = BTreeMap::new();
        let mut commands: BTreeMap<String, Vec<Command>> = BTreeMap::new();
        if let Value::Obj(_, ev) = field(sm, "on", *sat)? {
            for (e, target) in ev {
                match target {
                    Value::Obj(_, t) => {
                        let mut cmds = Vec::new();
                        if let Some(v) = t.get("copy") {
                            cmds.push(Command::Copy(string(v, *sat)?));
                        }
                        if let Some(v) = t.get("focus") {
                            cmds.push(Command::Focus(string(v, *sat)?));
                        }
                        if !cmds.is_empty() {
                            commands.insert(e.clone(), cmds);
                        }
                        on.insert(e.clone(), string(field(t, "to", *sat)?, *sat)?);
                        if let Some(Value::Obj(_, set)) = t.get("set") {
                            let ops = parse_set_ops(set, *sat)?;
                            sets.insert(e.clone(), ops);
                        }
                        if let Some(Value::Obj(_, u)) = t.get("update") {
                            updates.insert(e.clone(), parse_update(u, *sat)?);
                        }
                    }
                    Value::Arr(items) => {
                        let branches = parse_branches(items, *sat)?;
                        let last = branches.last().expect("non-empty").clone();
                        on.insert(e.clone(), last.to.clone());
                        sets.insert(e.clone(), last.set.clone());
                        if let Some(u) = &last.update {
                            updates.insert(e.clone(), u.clone());
                        }
                        guards.insert(e.clone(), branches);
                    }
                    other => {
                        on.insert(e.clone(), string(other, *sat)?);
                    }
                }
            }
        }
        // `after: { ms, to, set }`: the timeout's updates are kept under the reserved event `$after`
        if let Some(Value::Obj(_, a)) = sm.get("after") {
            if let Some(Value::Obj(_, set)) = a.get("set") {
                let ops = parse_set_ops(set, *sat)?;
                sets.insert("$after".to_string(), ops);
            }
        }
        let after_val = match sm.get("after") {
            Some(Value::Obj(_, a)) if a.contains_key("branches") => {
                let Some(Value::Arr(items)) = a.get("branches") else {
                    return unsupported(*sat, "`branches` must be an array");
                };
                let branches = parse_branches(items, *sat)?;
                let last = branches.last().expect("non-empty").clone();
                sets.insert("$after".to_string(), last.set.clone());
                guards.insert("$after".to_string(), branches);
                Some((number(field(a, "ms", *sat)?, *sat)?, last.to))
            }
            Some(Value::Obj(_, a)) => Some((
                number(field(a, "ms", *sat)?, *sat)?,
                string(field(a, "to", *sat)?, *sat)?,
            )),
            Some(_) => return unsupported(*sat, "`after` must be { ms, to, set? }"),
            None => None,
        };
        out.insert(
            name.clone(),
            State {
                offset: *sat,
                commands,
                on,
                sets,
                guards,
                updates,
                keys: match sm.get("keys") {
                    Some(Value::Obj(_, k)) => {
                        let mut out = BTreeMap::new();
                        for (chord, ev) in k {
                            let norm = normalize_chord(chord).unwrap_or_else(|_| chord.clone());
                            if out.insert(norm.clone(), string(ev, *sat)?).is_some() {
                                return unsupported(
                                    *sat,
                                    "two spellings of one shortcut (chords are case-insensitive and modifier order does not matter)",
                                );
                            }
                        }
                        out
                    }
                    Some(_) => return unsupported(*sat, "`keys` is { chord: event }"),
                    None => BTreeMap::new(),
                },
                invariants: match sm.get("with") {
                    Some(Value::Obj(_, w)) => parse_invariants(w, *sat)?,
                    Some(_) => return unsupported(*sat, "`with` must be an object"),
                    None => BTreeMap::new(),
                },
                after: after_val,
                view: node(field(sm, "view", *sat)?)?,
            },
        );
    }
    let mut context = BTreeMap::new();
    let mut ints = BTreeMap::new();
    let mut choices = BTreeMap::new();
    let mut strings = BTreeMap::new();
    match m.get("context") {
        Some(Value::Obj(_, c)) => {
            for (k, v) in c {
                match v {
                    Value::Obj(_, o) if matches!(o.get("kind"), Some(Value::Str(k)) if k == "choice") => {
                        let Value::Arr(opts) = field(o, "options", at)? else {
                            return unsupported(at, "`options` must be an array of strings");
                        };
                        let spec = ChoiceSpec {
                            initial: string(field(o, "value", at)?, at)?,
                            options: opts
                                .iter()
                                .map(|x| string(x, at))
                                .collect::<Result<_, _>>()?,
                        };
                        context.insert(k.clone(), spec.initial.clone());
                        choices.insert(k.clone(), spec);
                    }
                    Value::Obj(_, o) if matches!(o.get("kind"), Some(Value::Str(k)) if k == "string") => {
                        let spec = StringSpec {
                            initial: string(field(o, "value", at)?, at)?,
                            max_len: number(field(o, "maxLen", at)?, at)?,
                            narrow: matches!(o.get("narrow"), Some(Value::Bool(true))),
                        };
                        context.insert(k.clone(), spec.initial.clone());
                        strings.insert(k.clone(), spec);
                    }
                    Value::Obj(_, o) => {
                        ints.insert(
                            k.clone(),
                            IntSpec {
                                initial: number(field(o, "value", at)?, at)?,
                                min: number(field(o, "min", at)?, at)?,
                                max: number(field(o, "max", at)?, at)?,
                            },
                        );
                    }
                    _ => {
                        context.insert(k.clone(), string(v, at)?);
                    }
                }
            }
        }
        Some(_) => {
            return unsupported(
                at,
                "`context` must be an object of string literals, int({ value, min, max }) or choice({ value, options })",
            )
        }
        None => {}
    }
    let mut derived = BTreeMap::new();
    if let Some(d) = m.get("derived") {
        let Value::Obj(_, d) = d else {
            return unsupported(
                at,
                "`derived` must be an object of derive({ from, options, fn })",
            );
        };
        for (k, v) in d {
            let Value::Obj(_, o) = v else {
                return unsupported(at, "`derived` values are derive({ from, options, fn })");
            };
            let strs = |name: &str| -> Result<Vec<String>, Unsupported> {
                match field(o, name, at)? {
                    Value::Arr(xs) => xs.iter().map(|x| string(x, at)).collect(),
                    _ => unsupported(at, "`from` and `options` of derive() are arrays of strings"),
                }
            };
            let fn_id = match o.get("fn") {
                Some(Value::Obj(_, f)) => match f.get("id") {
                    Some(Value::Num(n)) => *n as u32,
                    _ => return unsupported(at, "derive() needs `fn: fn(...)`"),
                },
                _ => return unsupported(at, "derive() needs `fn: fn(...)`"),
            };
            let range = match (o.get("min"), o.get("max")) {
                (Some(lo), Some(hi)) => Some((number(lo, at)?, number(hi, at)?)),
                (None, None) => None,
                _ => return unsupported(at, "a derived int declares both `min` and `max`"),
            };
            let spec = DerivedSpec {
                from: strs("from")?,
                options: if range.is_some() {
                    Vec::new()
                } else {
                    strs("options")?
                },
                range,
                fn_id,
            };
            if let Some((lo, hi)) = range {
                // a derived int is an int nothing sets: shapes, lists and texts use it like any other
                ints.insert(
                    k.clone(),
                    IntSpec {
                        initial: lo,
                        min: lo,
                        max: hi,
                    },
                );
            } else {
                let first = spec.options.first().cloned().unwrap_or_default();
                context.insert(k.clone(), first.clone());
                choices.insert(
                    k.clone(),
                    ChoiceSpec {
                        initial: first,
                        options: spec.options.clone(),
                    },
                );
            }
            derived.insert(k.clone(), spec);
        }
    }
    let mut resources = BTreeMap::new();
    match m.get("resources") {
        Some(Value::Obj(_, r)) => {
            for (k, rv) in r {
                let spec = match rv {
                    Value::Obj(_, o) => ResourceSpec {
                        load: match o.get("load") {
                            Some(v) => Some(string(v, at)?),
                            None => None,
                        },
                        request: match o.get("request") {
                            Some(Value::Obj(_, r)) => Some((
                                string(field(r, "method", at)?, at)?,
                                string(field(r, "path", at)?, at)?,
                            )),
                            Some(_) => return unsupported(at, "`request` is { method, path }"),
                            None => None,
                        },
                        schemas: match o.get("responses") {
                            Some(Value::Obj(_, rs)) => rs
                                .iter()
                                .filter_map(|(k, v)| match v {
                                    Value::Obj(_, r) => {
                                        r.get("schema").map(|s| (k.clone(), json_of(s)))
                                    }
                                    _ => None,
                                })
                                .collect(),
                            _ => BTreeMap::new(),
                        },
                        responses: match o.get("responses") {
                            Some(Value::Obj(_, rs)) => {
                                let mut out = BTreeMap::new();
                                for (outcome, v) in rs {
                                    let Value::Obj(_, r) = v else {
                                        return unsupported(at, "a response is { status, body }");
                                    };
                                    let status = number(field(r, "status", at)?, at)?;
                                    let body = r.get("body").map_or("null".to_string(), json_of);
                                    out.insert(outcome.clone(), (status as u32, body));
                                }
                                out
                            }
                            Some(_) => {
                                return unsupported(
                                    at,
                                    "`responses` is { outcome: { status, body } }",
                                )
                            }
                            None => BTreeMap::new(),
                        },
                        concurrency: match o.get("concurrency") {
                            Some(v) => {
                                let c = string(v, at)?;
                                if !matches!(c.as_str(), "latest" | "cancel" | "queue" | "ignore") {
                                    return unsupported(
                                        at,
                                        "`concurrency` must be latest, cancel, queue or ignore",
                                    );
                                }
                                Some(c)
                            }
                            None => None,
                        },
                        errors: match o.get("errors") {
                            Some(Value::Obj(_, es)) => {
                                let mut out = BTreeMap::new();
                                for (kind, ev) in es {
                                    let recover = match ev {
                                        Value::Obj(_, e) => match e.get("recover") {
                                            Some(v) => Some(string(v, at)?),
                                            None => None,
                                        },
                                        _ => None,
                                    };
                                    out.insert(kind.clone(), recover);
                                }
                                out
                            }
                            _ => BTreeMap::new(),
                        },
                        retry_max: match o.get("retry") {
                            Some(Value::Obj(_, rt)) => match rt.get("max") {
                                Some(v) => Some(number(v, at)?),
                                None => None,
                            },
                            _ => None,
                        },
                    },
                    _ => return unsupported(at, "a resource is resource({ load, retry? })"),
                };
                context.insert(k.clone(), "idle".into());
                choices.insert(
                    k.clone(),
                    ChoiceSpec {
                        initial: "idle".into(),
                        options: spec.states(),
                    },
                );
                resources.insert(k.clone(), spec);
            }
        }
        Some(_) => return unsupported(at, "`resources` must be an object of resource({ ... })"),
        None => {}
    }
    let mut sockets = BTreeMap::new();
    let mut socket_keys = Vec::new();
    match m.get("sockets") {
        Some(Value::Obj(_, ss)) => {
            for (k, sv) in ss {
                let Value::Obj(_, o) = sv else {
                    return unsupported(at, "a socket is socket({ open, retry?, messages })");
                };
                let mut messages = BTreeMap::new();
                match o.get("messages") {
                    Some(Value::Obj(_, ms)) => {
                        for (kind, mv) in ms {
                            let Value::Obj(_, mo) = mv else {
                                return unsupported(
                                    at,
                                    "a message is { payload?, update: { reads, writes, fn } }",
                                );
                            };
                            let payload = match mo.get("payload") {
                                None => None,
                                Some(Value::Obj(_, p)) => Some(match p.get("kind") {
                                    Some(Value::Str(s)) if s == "choice" => {
                                        let Value::Arr(opts) = field(p, "options", at)? else {
                                            return unsupported(
                                                at,
                                                "`options` must be an array of strings",
                                            );
                                        };
                                        Payload::Choice(
                                            opts.iter()
                                                .map(|x| string(x, at))
                                                .collect::<Result<_, _>>()?,
                                        )
                                    }
                                    Some(Value::Str(s)) if s == "string" => {
                                        Payload::Text(number(field(p, "maxLen", at)?, at)?)
                                    }
                                    _ => Payload::Int(
                                        number(field(p, "min", at)?, at)?,
                                        number(field(p, "max", at)?, at)?,
                                    ),
                                }),
                                Some(_) => {
                                    return unsupported(
                                        at,
                                        "`payload` is t.int, t.choice or t.text",
                                    )
                                }
                            };
                            let Some(Value::Obj(_, u)) = mo.get("update") else {
                                return unsupported(
                                    at,
                                    "a message needs `update: { reads, writes, fn }`",
                                );
                            };
                            messages.insert(
                                kind.clone(),
                                MessageSpec {
                                    payload,
                                    update: parse_update(u, at)?,
                                },
                            );
                        }
                    }
                    Some(_) => return unsupported(at, "`messages` is an object of message kinds"),
                    None => {}
                }
                sockets.insert(
                    k.clone(),
                    SocketSpec {
                        open: match o.get("open") {
                            Some(v) => Some(string(v, at)?),
                            None => None,
                        },
                        retry_max: match o.get("retry") {
                            Some(Value::Obj(_, rt)) => match rt.get("max") {
                                Some(v) => Some(number(v, at)?),
                                None => None,
                            },
                            _ => None,
                        },
                        messages,
                    },
                );
                context.insert(k.clone(), "idle".into());
                choices.insert(
                    k.clone(),
                    ChoiceSpec {
                        initial: "idle".into(),
                        options: SocketSpec::STATES.iter().map(|s| s.to_string()).collect(),
                    },
                );
                socket_keys.push(k.clone());
            }
        }
        Some(_) => return unsupported(at, "`sockets` must be an object of socket({ ... })"),
        None => {}
    }
    let mut files = BTreeMap::new();
    match m.get("files") {
        Some(Value::Obj(_, fs)) => {
            for (k, fv) in fs {
                let Value::Obj(_, o) = fv else {
                    return unsupported(at, "a file pick is fileInput({ pick, accept, maxKb })");
                };
                let accept = match o.get("accept") {
                    Some(Value::Arr(xs)) => {
                        xs.iter().map(|x| string(x, at)).collect::<Result<_, _>>()?
                    }
                    _ => Vec::new(),
                };
                files.insert(
                    k.clone(),
                    FileSpec {
                        pick: match o.get("pick") {
                            Some(v) => Some(string(v, at)?),
                            None => None,
                        },
                        accept,
                        max_kb: match o.get("maxKb") {
                            Some(v) => Some(number(v, at)?),
                            None => None,
                        },
                    },
                );
                context.insert(k.clone(), "idle".into());
                choices.insert(
                    k.clone(),
                    ChoiceSpec {
                        initial: "idle".into(),
                        options: FileSpec::STATES.iter().map(|s| s.to_string()).collect(),
                    },
                );
                socket_keys.push(k.clone());
            }
        }
        Some(_) => return unsupported(at, "`files` must be an object of fileInput({ ... })"),
        None => {}
    }
    let mut environment = std::collections::BTreeSet::new();
    environment.extend(socket_keys);
    match m.get("environment") {
        Some(Value::Obj(_, e)) => {
            for (k, v) in e {
                let Value::Obj(_, o) = v else {
                    return unsupported(at, "an environment key is choice({ value, options })");
                };
                let Value::Arr(opts) = field(o, "options", at)? else {
                    return unsupported(at, "`options` must be an array of strings");
                };
                let spec = ChoiceSpec {
                    initial: string(field(o, "value", at)?, at)?,
                    options: opts
                        .iter()
                        .map(|x| string(x, at))
                        .collect::<Result<_, _>>()?,
                };
                context.insert(k.clone(), spec.initial.clone());
                choices.insert(k.clone(), spec);
                environment.insert(k.clone());
            }
        }
        Some(_) => {
            return unsupported(
                at,
                "`environment` must be an object of choice({ value, options })",
            )
        }
        None => {}
    }
    let scenarios = match m.get("scenarios") {
        Some(v) => crate::sim::parse(v, at)?,
        None => Vec::new(),
    };
    let storage = match m.get("storage") {
        Some(Value::Obj(_, s)) => {
            let keys = match s.get("keys") {
                Some(Value::Arr(xs)) => xs
                    .iter()
                    .map(|x| string(x, at))
                    .collect::<Result<Vec<_>, _>>()?,
                _ => return unsupported(at, "`storage.keys` is an array of context keys"),
            };
            let mut migrations = Vec::new();
            if let Some(Value::Arr(ms)) = s.get("migrate") {
                for mv in ms {
                    let Value::Obj(_, mo) = mv else {
                        return unsupported(at, "a migration is { from, samples, fn }");
                    };
                    let fn_id = match mo.get("fn") {
                        Some(Value::Obj(_, f)) => match f.get("id") {
                            Some(Value::Num(n)) => *n as u32,
                            _ => return unsupported(at, "a migration needs `fn: fn(...)`"),
                        },
                        _ => return unsupported(at, "a migration needs `fn: fn(...)`"),
                    };
                    migrations.push(Migration {
                        from: number(field(mo, "from", at)?, at)? as u32,
                        samples: match mo.get("samples") {
                            Some(Value::Arr(xs)) => xs.iter().map(json_of).collect(),
                            _ => Vec::new(),
                        },
                        fn_id,
                    });
                }
            }
            Some(StorageSpec {
                name: string(field(s, "name", at)?, at)?,
                keys,
                version: match s.get("version") {
                    Some(v) => number(v, at)? as u32,
                    None => 1,
                },
                migrations,
                discard_older: matches!(s.get("discardOlder"), Some(Value::Bool(true))),
                status: match s.get("status") {
                    Some(v) => Some(string(v, at)?),
                    None => None,
                },
            })
        }
        Some(_) => {
            return unsupported(
                at,
                "`storage` is { name, keys, version, migrate?, status? }",
            )
        }
        None => None,
    };
    let mut routes = Vec::new();
    match m.get("routes") {
        Some(Value::Arr(items)) => {
            for it in items {
                let Value::Obj(_, o) = it else {
                    return unsupported(at, "a route is { path, state }");
                };
                let redirect = match o.get("redirect") {
                    Some(v) => Some(string(v, at)?),
                    None => None,
                };
                routes.push(RouteDecl {
                    path: string(field(o, "path", at)?, at)?,
                    state: match (o.get("state"), &redirect) {
                        (Some(v), _) => string(v, at)?,
                        (None, Some(_)) => String::new(),
                        (None, None) => {
                            return unsupported(at, "a route needs `state` (or `redirect`)")
                        }
                    },
                    redirect,
                    guard: match o.get("guard") {
                        Some(Value::Obj(_, g)) => {
                            let reads = match g.get("reads") {
                                Some(Value::Arr(xs)) => xs
                                    .iter()
                                    .map(|x| string(x, at))
                                    .collect::<Result<Vec<_>, _>>()?,
                                _ => return unsupported(at, "a guard needs `reads: [keys]`"),
                            };
                            let fn_id = match g.get("fn") {
                                Some(Value::Obj(_, f)) => match f.get("id") {
                                    Some(Value::Num(n)) => *n as u32,
                                    _ => return unsupported(at, "a guard needs `fn: fn(...)`"),
                                },
                                _ => return unsupported(at, "a guard needs `fn: fn(...)`"),
                            };
                            Some(GuardSpec {
                                reads,
                                fn_id,
                                otherwise: string(field(g, "else", at)?, at)?,
                            })
                        }
                        Some(_) => return unsupported(at, "`guard` is { reads, fn, else }"),
                        None => None,
                    },
                    title: match o.get("title") {
                        Some(v) => Some(string(v, at)?),
                        None => None,
                    },
                });
            }
        }
        Some(_) => return unsupported(at, "`routes` must be an array of { path, state }"),
        None => {}
    }
    let not_found = match m.get("notFound") {
        Some(v) => Some(string(v, at)?),
        None => None,
    };
    for st in out.values_mut() {
        resolve_shapes(&mut st.view, &ints);
        widen_texts(&mut st.view, &ints, &choices, &strings);
    }
    Ok(Machine {
        offset: at,
        id: string(field(m, "id", at)?, at)?,
        initial: string(field(m, "initial", at)?, at)?,
        context,
        ints,
        choices,
        strings,
        derived,
        resources,
        sockets,
        files,
        scenarios,
        storage,
        environment,
        routes,
        not_found,
        states: out,
    })
}

/// A `when` condition as the checker sees it (SUI-SPEC-M-WHEN-VALUES). `Node::when` stores the
/// atom's canonical name plus the truth value the node needs: `key` (non-empty), `key<n`
/// (shorter than n) or `key!=other` (differs from `other`).
#[derive(Debug, Clone, PartialEq)]
pub enum Atom {
    NonEmpty(String),
    Shorter(String, usize),
    Differs(String, String),
    /// An int is at least n.
    AtLeast(String, f64),
    /// The value is exactly this string (SUI-SPEC-M-WHEN-EQUALS).
    Equals(String, String),
    /// An int is greater than another int (SUI-SPEC-M-WHEN-LOGIC).
    Gt(String, String),
}

impl Atom {
    pub fn parse(name: &str) -> Atom {
        // keys never contain operator characters, so the first one ends the key
        let Some(at) = name.find(['!', '<', '>', '=']) else {
            return Atom::NonEmpty(name.into());
        };
        let (k, rest) = name.split_at(at);
        if let Some(o) = rest.strip_prefix("!=") {
            Atom::Differs(k.into(), o.into())
        } else if let Some(n) = rest.strip_prefix(">=") {
            Atom::AtLeast(k.into(), n.parse().unwrap_or(0.0))
        } else if let Some(o) = rest.strip_prefix('>') {
            Atom::Gt(k.into(), o.into())
        } else if let Some(n) = rest.strip_prefix('<') {
            Atom::Shorter(k.into(), n.parse().unwrap_or(0))
        } else if let Some(v) = rest.strip_prefix("==") {
            Atom::Equals(k.into(), v.into())
        } else {
            Atom::NonEmpty(name.into())
        }
    }

    /// Context keys the condition reads.
    pub fn keys(&self) -> Vec<&str> {
        match self {
            Atom::NonEmpty(k) | Atom::Shorter(k, _) | Atom::AtLeast(k, _) | Atom::Equals(k, _) => {
                vec![k]
            }
            Atom::Differs(k, o) | Atom::Gt(k, o) => vec![k, o],
        }
    }

    pub fn holds(&self, ctx: &BTreeMap<String, String>) -> bool {
        let get = |k: &str| ctx.get(k).map_or("", String::as_str);
        match self {
            Atom::NonEmpty(k) => !get(k).is_empty(),
            Atom::Shorter(k, n) => get(k).chars().count() < *n,
            Atom::Differs(k, o) => get(k) != get(o),
            Atom::AtLeast(k, n) => get(k).parse::<f64>().is_ok_and(|v| v >= *n),
            Atom::Equals(k, v) => get(k) == v,
            Atom::Gt(k, o) => match (get(k).parse::<f64>(), get(o).parse::<f64>()) {
                (Ok(a), Ok(b)) => a > b,
                _ => false,
            },
        }
    }

    /// Label of a truth value in a state name, e.g. `email=empty` or `pw<8=yes`.
    pub fn label(&self, value: bool) -> &'static str {
        match (self, value) {
            (Atom::NonEmpty(_), true) => "nonempty",
            (Atom::NonEmpty(_), false) => "empty",
            (_, true) => "yes",
            (_, false) => "no",
        }
    }
}

/// A `when` condition: one atom with the truth value the node needs, or a logical combination
/// (SUI-SPEC-M-WHEN-LOGIC).
#[derive(Debug, Clone, PartialEq)]
pub enum WhenExpr {
    Atom(String, bool),
    All(Vec<WhenExpr>),
    Any(Vec<WhenExpr>),
    Not(Box<WhenExpr>),
}

impl WhenExpr {
    /// Canonical names of every atom the expression reads.
    pub fn atoms(&self, out: &mut std::collections::BTreeSet<String>) {
        match self {
            WhenExpr::Atom(a, _) => {
                out.insert(a.clone());
            }
            WhenExpr::All(v) | WhenExpr::Any(v) => v.iter().for_each(|e| e.atoms(out)),
            WhenExpr::Not(e) => e.atoms(out),
        }
    }

    /// Truth under an assignment of atoms; atoms outside the assignment count as satisfied.
    pub fn eval(&self, assign: &BTreeMap<String, bool>) -> bool {
        match self {
            WhenExpr::Atom(a, want) => assign.get(a).is_none_or(|v| v == want),
            WhenExpr::All(v) => v.iter().all(|e| e.eval(assign)),
            WhenExpr::Any(v) => v.iter().any(|e| e.eval(assign)),
            WhenExpr::Not(e) => !e.eval(assign),
        }
    }
}

fn parse_when(w: &BTreeMap<String, Value>, at: u32) -> Result<WhenExpr, Unsupported> {
    let list = |v: &Value| -> Result<Vec<WhenExpr>, Unsupported> {
        let Value::Arr(items) = v else {
            return unsupported(at, "`all`/`any` take an array of conditions");
        };
        items
            .iter()
            .map(|i| match i {
                Value::Obj(_, o) => parse_when(o, at),
                _ => unsupported(at, "a condition must be an object"),
            })
            .collect()
    };
    if let Some(v) = w.get("all") {
        return Ok(WhenExpr::All(list(v)?));
    }
    if let Some(v) = w.get("any") {
        return Ok(WhenExpr::Any(list(v)?));
    }
    if let Some(Value::Obj(_, o)) = w.get("not") {
        return Ok(WhenExpr::Not(Box::new(parse_when(o, at)?)));
    }
    let key = string(field(w, "key", at)?, at)?;
    let (atom, want) = match string(field(w, "is", at)?, at)?.as_str() {
        "nonempty" => (key, true),
        "empty" => (key, false),
        "shorterThan" => {
            let len = number(field(w, "n", at)?, at)?;
            (format!("{key}<{len}"), true)
        }
        "equals" => (
            format!("{key}=={}", string(field(w, "value", at)?, at)?),
            true,
        ),
        "notEquals" => (
            format!("{key}=={}", string(field(w, "value", at)?, at)?),
            false,
        ),
        "atLeast" => {
            let n = number(field(w, "n", at)?, at)?;
            (format!("{key}>={n}"), true)
        }
        "atMost" => {
            let n = number(field(w, "n", at)?, at)?;
            (format!("{key}>={}", n + 1.0), false)
        }
        is @ ("above" | "notAbove") => {
            let than = string(field(w, "than", at)?, at)?;
            (format!("{key}>{than}"), is == "above")
        }
        is @ ("differs" | "same") => {
            let from = string(field(w, "from", at)?, at)?;
            (format!("{key}!={from}"), is == "differs")
        }
        _ => {
            return unsupported(
                at,
                "`when.is` must be empty, nonempty, shorterThan/atLeast/atMost (with n), above/notAbove (with than), equals/notEquals (with value), differs or same (with from); or use all/any/not",
            )
        }
    };
    Ok(WhenExpr::Atom(atom, want))
}
