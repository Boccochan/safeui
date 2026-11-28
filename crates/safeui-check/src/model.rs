//! Static extraction of `machine({...})` declarations from TS source (SUI-SPEC-M-EXTRACT).
//!
//! Only literals and the library constructors are evaluated. Anything else is
//! reported (never guessed) so the checker never claims more than it knows.

use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Declaration, Expression, ObjectPropertyKind,
    Program, PropertyKey, Statement, VariableDeclarationKind,
};
use oxc_span::GetSpan;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Obj(u32, BTreeMap<String, Value>),
    Arr(Vec<Value>),
    Str(String),
    Num(f64),
    Bool(bool),
}

/// A construct that cannot be evaluated statically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    pub offset: u32,
    pub what: String,
}

fn unsupported<T>(offset: u32, what: &str) -> Result<T, Unsupported> {
    Err(Unsupported {
        offset,
        what: what.to_string(),
    })
}

pub type Env<'a, 'b> = BTreeMap<String, &'b Expression<'a>>;

const MAX_DEPTH: u32 = 32;

/// Top-level `const NAME = <expr>` declarations (also `export const`).
pub fn collect_consts<'a, 'b>(program: &'b Program<'a>) -> Env<'a, 'b> {
    let mut env = Env::new();
    for stmt in &program.body {
        let decl = match stmt {
            Statement::VariableDeclaration(d) => Some(&**d),
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::VariableDeclaration(d) => Some(&**d),
                _ => None,
            },
            _ => None,
        };
        let Some(decl) = decl else { continue };
        if decl.kind != VariableDeclarationKind::Const {
            continue;
        }
        for d in &decl.declarations {
            if let (Some(id), Some(init)) = (d.id.get_binding_identifier(), &d.init) {
                env.insert(id.name.to_string(), init);
            }
        }
    }
    env
}

pub fn eval(e: &Expression<'_>, env: &Env<'_, '_>, depth: u32) -> Result<Value, Unsupported> {
    if depth > MAX_DEPTH {
        return unsupported(e.span().start, "reference chain too deep or cyclic");
    }
    match e {
        Expression::Identifier(id) => match env.get(id.name.as_str()) {
            Some(target) => eval(target, env, depth + 1),
            None => unsupported(
                id.span.start,
                &format!("reference to `{}` which is not a top-level const", id.name),
            ),
        },
        Expression::StringLiteral(s) => Ok(Value::Str(s.value.to_string())),
        Expression::NumericLiteral(n) => Ok(Value::Num(n.value)),
        Expression::BooleanLiteral(b) => Ok(Value::Bool(b.value)),
        Expression::ParenthesizedExpression(p) => eval(&p.expression, env, depth),
        Expression::TSAsExpression(a) => eval(&a.expression, env, depth),
        Expression::ArrayExpression(a) => {
            let mut items = Vec::new();
            for el in &a.elements {
                match el {
                    ArrayExpressionElement::SpreadElement(s) => {
                        // SUI-SPEC-M-CONST: spreading a statically known array is allowed.
                        match eval(&s.argument, env, depth)? {
                            Value::Arr(inner) => items.extend(inner),
                            _ => return unsupported(s.span.start, "spread of a non-array"),
                        }
                    }
                    ArrayExpressionElement::Elision(el) => {
                        return unsupported(el.span.start, "array hole")
                    }
                    other => items.push(eval(other.to_expression(), env, depth)?),
                }
            }
            Ok(Value::Arr(items))
        }
        Expression::ObjectExpression(o) => {
            let mut map = BTreeMap::new();
            for p in &o.properties {
                let ObjectPropertyKind::ObjectProperty(p) = p else {
                    return unsupported(o.span.start, "spread in object");
                };
                let key = match &p.key {
                    PropertyKey::StaticIdentifier(i) => i.name.to_string(),
                    PropertyKey::StringLiteral(s) => s.value.to_string(),
                    other => return unsupported(other.span().start, "computed property key"),
                };
                map.insert(key, eval(&p.value, env, depth)?);
            }
            Ok(Value::Obj(o.span.start, map))
        }
        Expression::CallExpression(c) => eval_call(c, env, depth),
        other => unsupported(
            other.span().start,
            "expression that is not a literal or library constructor",
        ),
    }
}

fn eval_call(c: &CallExpression<'_>, env: &Env<'_, '_>, depth: u32) -> Result<Value, Unsupported> {
    let Expression::Identifier(callee) = &c.callee else {
        return unsupported(c.span.start, "call to a non-identifier");
    };
    let name = callee.name.as_str();
    let Some(arg) = c.arguments.first() else {
        return unsupported(c.span.start, "constructor call without argument");
    };
    let arg = eval(arg_expr(arg, c.span.start)?, env, depth)?;
    match (name, arg) {
        ("space" | "radius", Value::Num(n)) => Ok(Value::Num(n * 4.0)),
        ("color", Value::Str(s)) => Ok(Value::Str(s)),
        ("stack" | "row" | "text" | "button" | "input" | "layer", Value::Obj(at, mut map)) => {
            map.insert("kind".into(), Value::Str(name.into()));
            Ok(Value::Obj(at, map))
        }
        _ => unsupported(c.span.start, &format!("call to `{name}`")),
    }
}

fn arg_expr<'a, 'b>(a: &'b Argument<'a>, at: u32) -> Result<&'b Expression<'a>, Unsupported> {
    match a {
        Argument::SpreadElement(_) => unsupported(at, "spread argument"),
        other => Ok(other.to_expression()),
    }
}

/// Evaluate the first argument of a `machine(...)` call.
pub fn eval_machine_call(c: &CallExpression<'_>, env: &Env<'_, '_>) -> Result<Value, Unsupported> {
    let Some(arg) = c.arguments.first() else {
        return unsupported(c.span.start, "machine() without argument");
    };
    eval(arg_expr(arg, c.span.start)?, env, 0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Machine {
    pub offset: u32,
    pub id: String,
    pub initial: String,
    /// Declared context keys (initial string values); inputs bind to these (SUI-SPEC-M-BIND).
    pub context: BTreeMap<String, String>,
    pub states: BTreeMap<String, State>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub offset: u32,
    pub on: BTreeMap<String, String>,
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
    pub padding: f64,
    /// Cross-axis alignment of children: "start" (default), "center" or "end".
    pub align: String,
    /// Input width in display cells.
    pub cols: Option<f64>,
    /// Typography variant of a text: body, heading or caption (SUI-SPEC-M-TYPO).
    pub variant: String,
    /// Text wraps inside a `cols` wide box.
    pub wrap: bool,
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
        padding: 0.0,
        align: "start".into(),
        cols: None,
        variant: "body".into(),
        wrap: false,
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
            if let Some(v) = m.get("align") {
                n.align = string(v, at)?;
                if !matches!(n.align.as_str(), "start" | "center" | "end") {
                    return unsupported(at, "`align` must be start, center or end");
                }
            }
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
            n.place = string(field(m, "place", at)?, at)?;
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
            let nonempty = match string(field(w, "is", at)?, at)?.as_str() {
                "nonempty" => true,
                "empty" => false,
                _ => return unsupported(at, "`when.is` must be \"empty\" or \"nonempty\""),
            };
            n.when = Some((key, nonempty));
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
        if let Value::Obj(_, ev) = field(sm, "on", *sat)? {
            for (e, target) in ev {
                on.insert(e.clone(), string(target, *sat)?);
            }
        }
        out.insert(
            name.clone(),
            State {
                offset: *sat,
                on,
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
    match m.get("context") {
        Some(Value::Obj(_, c)) => {
            for (k, v) in c {
                context.insert(k.clone(), string(v, at)?);
            }
        }
        Some(_) => return unsupported(at, "`context` must be an object of string literals"),
        None => {}
    }
    Ok(Machine {
        offset: at,
        id: string(field(m, "id", at)?, at)?,
        initial: string(field(m, "initial", at)?, at)?,
        context,
        states: out,
    })
}
