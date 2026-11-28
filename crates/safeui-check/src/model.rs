//! Conversion of statically evaluated `machine({...})` values into the checker's model
//! (SUI-SPEC-M-EXTRACT). Evaluation itself lives in `eval.rs`.

use crate::eval::unsupported;
pub use crate::eval::{collect_consts, eval_machine_call, Env, Unsupported, Value};
use std::collections::BTreeMap;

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
}

/// Parse a normalised op: `+n`/`-n` (delta) or `=n` (assign).
pub fn parse_op(op: &str) -> Option<SetOp> {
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
    pub states: BTreeMap<String, State>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub offset: u32,
    pub on: BTreeMap<String, String>,
    /// event -> (int key -> normalised op) applied when the transition fires.
    pub sets: BTreeMap<String, BTreeMap<String, String>>,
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
    Layer,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub offset: u32,
    pub kind: Kind,
    pub id: String,
    pub children: Vec<Node>,
    pub gap: f64,
    /// text content or button label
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
    /// Choices of a `select` (SUI-SPEC-M-SELECT).
    pub options: Vec<String>,
    /// Progress bar value and maximum (SUI-SPEC-M-PROGRESS).
    pub value: Option<f64>,
    pub max: Option<f64>,
    /// stack/row stretches to the available width (SUI-SPEC-M-FILL).
    pub fill: bool,
    /// Row main-axis distribution: start (default), center, end or between.
    pub justify: String,
    /// Event an input sends when edited.
    pub on_input: Option<String>,
    /// Context key an input is bound to.
    pub bind: Option<String>,
    /// Show this node only when context[key] is non-empty (true) or empty (false) (SUI-SPEC-M-WHEN).
    pub when: Option<(String, bool)>,
    /// Palette token of the text colour (text, button label).
    pub color: Option<String>,
    /// Palette token of the background (stack, row, button, layer).
    pub background: Option<String>,
    /// Statechart event a button sends.
    pub on_press: String,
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
        _ => Kind::Layer,
    };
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
        options: vec![],
        value: None,
        max: None,
        fill: false,
        justify: "start".into(),
        on_input: None,
        bind: None,
        when: None,
        color: None,
        background: None,
        on_press: String::new(),
    };
    if matches!(kind, Kind::Stack | Kind::Row | Kind::Layer) {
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
            if let Some(v) = m.get("justify") {
                n.justify = string(v, at)?;
                if kind != Kind::Row
                    || !matches!(n.justify.as_str(), "start" | "center" | "end" | "between")
                {
                    return unsupported(at, "`justify` is for rows: start, center, end or between");
                }
            }
            if let Some(v) = m.get("align") {
                n.align = string(v, at)?;
                if !matches!(n.align.as_str(), "start" | "center" | "end") {
                    return unsupported(at, "`align` must be start, center or end");
                }
            }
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
            n.label = string(field(m, "content", at)?, at)?;
            if let Some(v) = m.get("cols") {
                n.cols = Some(number(v, at)?);
            }
            if let Some(v) = m.get("variant") {
                n.variant = string(v, at)?;
            }
            if let Some(Value::Bool(b)) = m.get("wrap") {
                n.wrap = *b;
            }
        }
        Kind::Button => {
            n.label = string(field(m, "label", at)?, at)?;
            n.on_press = string(field(m, "onPress", at)?, at)?;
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
        Some(Value::Obj(_, w)) => {
            let key = string(field(w, "key", at)?, at)?;
            n.when = Some(match string(field(w, "is", at)?, at)?.as_str() {
                "nonempty" => (key, true),
                "empty" => (key, false),
                "shorterThan" => {
                    let len = number(field(w, "n", at)?, at)?;
                    (format!("{key}<{len}"), true)
                }
                is @ ("differs" | "same") => {
                    let from = string(field(w, "from", at)?, at)?;
                    (format!("{key}!={from}"), is == "differs")
                }
                _ => {
                    return unsupported(
                        at,
                        "`when.is` must be empty, nonempty, shorterThan (with n), differs or same (with from)",
                    )
                }
            });
        }
        Some(_) => return unsupported(at, "`when` must be { key, is }"),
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
        if let Value::Obj(_, ev) = field(sm, "on", *sat)? {
            for (e, target) in ev {
                match target {
                    Value::Obj(_, t) => {
                        on.insert(e.clone(), string(field(t, "to", *sat)?, *sat)?);
                        if let Some(Value::Obj(_, set)) = t.get("set") {
                            let mut ops = BTreeMap::new();
                            for (k, v) in set {
                                let op =
                                    match v {
                                        Value::Num(n) => format!("={n}"),
                                        Value::Str(s) if s.starts_with(['+', '-']) => s.clone(),
                                        Value::Str(s) => format!("={s}"),
                                        _ => return unsupported(
                                            *sat,
                                            "`set` values must be a number or a string like \"+1\"",
                                        ),
                                    };
                                ops.insert(k.clone(), op);
                            }
                            sets.insert(e.clone(), ops);
                        }
                    }
                    other => {
                        on.insert(e.clone(), string(other, *sat)?);
                    }
                }
            }
        }
        out.insert(
            name.clone(),
            State {
                offset: *sat,
                on,
                sets,
                after: match sm.get("after") {
                    Some(Value::Obj(_, a)) => Some((
                        number(field(a, "ms", *sat)?, *sat)?,
                        string(field(a, "to", *sat)?, *sat)?,
                    )),
                    Some(_) => return unsupported(*sat, "`after` must be { ms, to }"),
                    None => None,
                },
                view: node(field(sm, "view", *sat)?)?,
            },
        );
    }
    let mut context = BTreeMap::new();
    let mut ints = BTreeMap::new();
    match m.get("context") {
        Some(Value::Obj(_, c)) => {
            for (k, v) in c {
                match v {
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
                "`context` must be an object of string literals or int({ value, min, max })",
            )
        }
        None => {}
    }
    Ok(Machine {
        offset: at,
        id: string(field(m, "id", at)?, at)?,
        initial: string(field(m, "initial", at)?, at)?,
        context,
        ints,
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
}

impl Atom {
    pub fn parse(name: &str) -> Atom {
        if let Some((k, o)) = name.split_once("!=") {
            Atom::Differs(k.into(), o.into())
        } else if let Some((k, n)) = name.split_once('<') {
            Atom::Shorter(k.into(), n.parse().unwrap_or(0))
        } else {
            Atom::NonEmpty(name.into())
        }
    }

    /// Context keys the condition reads.
    pub fn keys(&self) -> Vec<&str> {
        match self {
            Atom::NonEmpty(k) | Atom::Shorter(k, _) => vec![k],
            Atom::Differs(k, o) => vec![k, o],
        }
    }

    pub fn holds(&self, ctx: &BTreeMap<String, String>) -> bool {
        let get = |k: &str| ctx.get(k).map_or("", String::as_str);
        match self {
            Atom::NonEmpty(k) => !get(k).is_empty(),
            Atom::Shorter(k, n) => get(k).chars().count() < *n,
            Atom::Differs(k, o) => get(k) != get(o),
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
