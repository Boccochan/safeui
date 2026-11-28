//! Static evaluator for `machine({...})` declarations (SUI-SPEC-M-EXTRACT, SUI-SPEC-M-CONST,
//! SUI-SPEC-M-HELPERS).
//!
//! Evaluates only what is knowable without running the program: literals, library constructors,
//! top-level consts, pure helper functions (single expression or `const`s then `return`), string
//! and number arithmetic, template literals, `cond ? a : b` on a known boolean, member access on
//! known objects, and `.map` over known arrays. Everything else is reported (never guessed) so the
//! checker never claims more than it knows.

use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionBody, BinaryOperator, CallExpression,
    Declaration, Expression, Function, FunctionBody, LogicalOperator, ObjectPropertyKind, Program,
    PropertyKey, Statement, UnaryOperator, VariableDeclarationKind,
};
use oxc_span::GetSpan;
use std::cell::Cell;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Obj(u32, BTreeMap<String, Value>),
    Arr(Vec<Value>),
    Str(String),
    Num(f64),
    Bool(bool),
    /// `undefined` / `null`: an object property with this value is left out.
    Undef,
}

/// A construct that cannot be evaluated statically.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    pub offset: u32,
    pub what: String,
}

pub(crate) fn unsupported<T>(offset: u32, what: &str) -> Result<T, Unsupported> {
    Err(Unsupported {
        offset,
        what: what.to_string(),
    })
}

/// A user-defined pure helper: parameter names plus how to compute its result.
#[derive(Clone)]
pub enum Callable<'a, 'b> {
    /// `(a, b) => expr`
    Arrow(Vec<String>, &'b Expression<'a>),
    /// `function f(a) { const x = ...; return expr; }` or `(a) => { ... }`
    Body(Vec<String>, &'b FunctionBody<'a>),
}

#[derive(Clone)]
pub enum Binding<'a, 'b> {
    Expr(&'b Expression<'a>),
    Func(Callable<'a, 'b>),
}

/// Top-level bindings: consts and pure helper functions.
pub type Env<'a, 'b> = BTreeMap<String, Binding<'a, 'b>>;

type Locals = BTreeMap<String, Value>;

/// Maximum nesting of references, calls and map bodies.
const MAX_DEPTH: u32 = 32;
/// Evaluation budget per machine (guards against exponential helper recursion).
const MAX_STEPS: u32 = 200_000;

thread_local! {
    static STEPS: Cell<u32> = const { Cell::new(0) };
}

fn params_of(f: &oxc_ast::ast::FormalParameters<'_>, at: u32) -> Result<Vec<String>, Unsupported> {
    if f.rest.is_some() {
        return unsupported(at, "rest parameters");
    }
    f.items
        .iter()
        .map(|p| match p.pattern.get_binding_identifier() {
            Some(id) if p.initializer.is_none() => Ok(id.name.to_string()),
            _ => unsupported(at, "only plain parameters are supported"),
        })
        .collect()
}

fn callable_from_function<'a, 'b>(f: &'b Function<'a>) -> Option<Callable<'a, 'b>> {
    let params = params_of(&f.params, f.span.start).ok()?;
    f.body.as_ref().map(|b| Callable::Body(params, b))
}

fn callable_from_expr<'a, 'b>(e: &'b Expression<'a>) -> Option<Callable<'a, 'b>> {
    match e {
        Expression::ArrowFunctionExpression(a) => {
            let params = params_of(&a.params, a.span.start).ok()?;
            match &a.body {
                ArrowFunctionBody::FunctionBody(b) => Some(Callable::Body(params, b)),
                other => Some(Callable::Arrow(params, other.as_expression()?)),
            }
        }
        Expression::FunctionExpression(f) => callable_from_function(f),
        _ => None,
    }
}

/// Top-level `const NAME = <expr>`, `export const`, and `function NAME() {}` declarations.
pub fn collect_consts<'a, 'b>(program: &'b Program<'a>) -> Env<'a, 'b> {
    let mut env = Env::new();
    for stmt in &program.body {
        let decl = match stmt {
            Statement::ExportDeclaration(e) => Some(&e.declaration),
            other => other.as_declaration(),
        };
        match decl {
            Some(Declaration::VariableDeclaration(d))
                if d.kind == VariableDeclarationKind::Const =>
            {
                for v in &d.declarations {
                    if let (Some(id), Some(init)) = (v.id.get_binding_identifier(), &v.init) {
                        let binding = match callable_from_expr(init) {
                            Some(c) => Binding::Func(c),
                            None => Binding::Expr(init),
                        };
                        env.insert(id.name.to_string(), binding);
                    }
                }
            }
            Some(Declaration::FunctionDeclaration(f)) => {
                if let (Some(id), Some(c)) = (&f.id, callable_from_function(f)) {
                    env.insert(id.name.to_string(), Binding::Func(c));
                }
            }
            _ => {}
        }
    }
    env
}

struct Scope<'s, 'a, 'b> {
    globals: &'s Env<'a, 'b>,
    locals: &'s Locals,
}

fn step(at: u32) -> Result<(), Unsupported> {
    STEPS.with(|s| {
        s.set(s.get() + 1);
        if s.get() > MAX_STEPS {
            unsupported(
                at,
                "evaluation is too large (helper recursion or huge expansion)",
            )
        } else {
            Ok(())
        }
    })
}

fn num_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        n.to_string()
    }
}

fn as_text(v: &Value, at: u32) -> Result<String, Unsupported> {
    match v {
        Value::Str(s) => Ok(s.clone()),
        Value::Num(n) => Ok(num_text(*n)),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Undef => Ok("undefined".to_string()),
        _ => unsupported(at, "an object or array cannot be turned into text"),
    }
}

/// JavaScript truthiness of a statically known value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Str(s) => !s.is_empty(),
        Value::Num(n) => *n != 0.0 && !n.is_nan(),
        Value::Undef => false,
        Value::Obj(..) | Value::Arr(_) => true,
    }
}

/// `===` on primitives; objects and arrays are not compared (identity is not statically known).
fn same(l: &Value, r: &Value, at: u32) -> Result<bool, Unsupported> {
    match (l, r) {
        (Value::Str(a), Value::Str(b)) => Ok(a == b),
        (Value::Num(a), Value::Num(b)) => Ok(a == b),
        (Value::Bool(a), Value::Bool(b)) => Ok(a == b),
        (Value::Undef, Value::Undef) => Ok(true),
        (Value::Obj(..) | Value::Arr(_), _) | (_, Value::Obj(..) | Value::Arr(_)) => {
            unsupported(at, "objects and arrays cannot be compared")
        }
        _ => Ok(false),
    }
}

fn eval(e: &Expression<'_>, sc: &Scope<'_, '_, '_>, depth: u32) -> Result<Value, Unsupported> {
    let at = e.span().start;
    step(at)?;
    if depth > MAX_DEPTH {
        return unsupported(
            at,
            "reference chain, helper recursion or nesting is too deep",
        );
    }
    match e {
        Expression::Identifier(id) => {
            if let Some(v) = sc.locals.get(id.name.as_str()) {
                return Ok(v.clone());
            }
            if id.name == "undefined" && !sc.globals.contains_key("undefined") {
                return Ok(Value::Undef);
            }
            match sc.globals.get(id.name.as_str()) {
                Some(Binding::Expr(target)) => {
                    // Top-level consts never see a helper's parameters.
                    let empty = Locals::new();
                    let inner = Scope {
                        globals: sc.globals,
                        locals: &empty,
                    };
                    eval(target, &inner, depth + 1)
                }
                Some(Binding::Func(_)) => unsupported(
                    id.span.start,
                    &format!(
                        "`{}` is a function; call it instead of using it as a value",
                        id.name
                    ),
                ),
                None => unsupported(
                    id.span.start,
                    &format!(
                        "reference to `{}` which is not a top-level const or parameter",
                        id.name
                    ),
                ),
            }
        }
        Expression::StringLiteral(s) => Ok(Value::Str(s.value.to_string())),
        Expression::NumericLiteral(n) => Ok(Value::Num(n.value)),
        Expression::BooleanLiteral(b) => Ok(Value::Bool(b.value)),
        Expression::ParenthesizedExpression(p) => eval(&p.expression, sc, depth),
        Expression::TSAsExpression(a) => eval(&a.expression, sc, depth),
        Expression::TemplateLiteral(t) => {
            let mut out = String::new();
            for (i, q) in t.quasis.iter().enumerate() {
                match &q.value.cooked {
                    Some(c) => out.push_str(c.as_str()),
                    None => return unsupported(q.span.start, "invalid escape in template literal"),
                }
                if let Some(x) = t.expressions.get(i) {
                    out.push_str(&as_text(&eval(x, sc, depth + 1)?, x.span().start)?);
                }
            }
            Ok(Value::Str(out))
        }
        Expression::BinaryExpression(b) => {
            let (l, r) = (
                eval(&b.left, sc, depth + 1)?,
                eval(&b.right, sc, depth + 1)?,
            );
            match (b.operator, &l, &r) {
                (BinaryOperator::Addition, Value::Num(x), Value::Num(y)) => Ok(Value::Num(x + y)),
                (BinaryOperator::Addition, Value::Str(_), _)
                | (BinaryOperator::Addition, _, Value::Str(_)) => Ok(Value::Str(format!(
                    "{}{}",
                    as_text(&l, at)?,
                    as_text(&r, at)?
                ))),
                (BinaryOperator::Subtraction, Value::Num(x), Value::Num(y)) => {
                    Ok(Value::Num(x - y))
                }
                (BinaryOperator::Multiplication, Value::Num(x), Value::Num(y)) => {
                    Ok(Value::Num(x * y))
                }
                (BinaryOperator::Division, Value::Num(x), Value::Num(y)) if *y != 0.0 => {
                    Ok(Value::Num(x / y))
                }
                (BinaryOperator::Remainder, Value::Num(x), Value::Num(y)) if *y != 0.0 => {
                    Ok(Value::Num(x % y))
                }
                (BinaryOperator::StrictEquality | BinaryOperator::Equality, _, _) => {
                    Ok(Value::Bool(same(&l, &r, at)?))
                }
                (BinaryOperator::StrictInequality | BinaryOperator::Inequality, _, _) => {
                    Ok(Value::Bool(!same(&l, &r, at)?))
                }
                (BinaryOperator::LessThan, Value::Num(x), Value::Num(y)) => Ok(Value::Bool(x < y)),
                (BinaryOperator::LessEqualThan, Value::Num(x), Value::Num(y)) => {
                    Ok(Value::Bool(x <= y))
                }
                (BinaryOperator::GreaterThan, Value::Num(x), Value::Num(y)) => {
                    Ok(Value::Bool(x > y))
                }
                (BinaryOperator::GreaterEqualThan, Value::Num(x), Value::Num(y)) => {
                    Ok(Value::Bool(x >= y))
                }
                _ => unsupported(
                    at,
                    "supported operators: string/number `+`, number `- * / %`, `=== !== == !=`, number `< <= > >=`, `&& || ??` and `!`",
                ),
            }
        }
        Expression::ConditionalExpression(c) => {
            if truthy(&eval(&c.test, sc, depth + 1)?) {
                eval(&c.consequent, sc, depth + 1)
            } else {
                eval(&c.alternate, sc, depth + 1)
            }
        }
        Expression::LogicalExpression(l) => {
            let left = eval(&l.left, sc, depth + 1)?;
            let take_left = match l.operator {
                LogicalOperator::And => !truthy(&left),
                LogicalOperator::Or => truthy(&left),
                LogicalOperator::Coalesce => !matches!(left, Value::Undef),
            };
            if take_left {
                Ok(left)
            } else {
                eval(&l.right, sc, depth + 1)
            }
        }
        Expression::UnaryExpression(u) => {
            let v = eval(&u.argument, sc, depth + 1)?;
            match (u.operator, &v) {
                (UnaryOperator::LogicalNot, _) => Ok(Value::Bool(!truthy(&v))),
                (UnaryOperator::UnaryNegation, Value::Num(n)) => Ok(Value::Num(-n)),
                (UnaryOperator::UnaryPlus, Value::Num(n)) => Ok(Value::Num(*n)),
                _ => unsupported(at, "supported unary operators: `!`, and `-`/`+` on numbers"),
            }
        }
        Expression::NullLiteral(_) => Ok(Value::Undef),
        Expression::ArrayExpression(a) => {
            let mut items = Vec::new();
            for el in &a.elements {
                match el {
                    ArrayExpressionElement::SpreadElement(s) => {
                        // SUI-SPEC-M-CONST: spreading a statically known array is allowed.
                        match eval(&s.argument, sc, depth + 1)? {
                            Value::Arr(inner) => items.extend(inner),
                            _ => return unsupported(s.span.start, "spread of a non-array"),
                        }
                    }
                    ArrayExpressionElement::Elision(el) => {
                        return unsupported(el.span.start, "array hole")
                    }
                    other => items.push(eval(other.to_expression(), sc, depth + 1)?),
                }
            }
            Ok(Value::Arr(items))
        }
        Expression::ObjectExpression(o) => {
            let mut map = BTreeMap::new();
            for p in &o.properties {
                let p = match p {
                    ObjectPropertyKind::ObjectProperty(p) => p,
                    ObjectPropertyKind::SpreadProperty(sp) => {
                        // spreading a statically known object (e.g. shared event maps)
                        match eval(&sp.argument, sc, depth + 1)? {
                            Value::Obj(_, inner) => map.extend(inner),
                            Value::Undef => {}
                            _ => return unsupported(sp.span.start, "spread of a non-object"),
                        }
                        continue;
                    }
                };
                let key =
                    match &p.key {
                        // `{ [expr]: v }` with a statically known string/number key (SUI-SPEC-M-EVAL-COMPUTED-KEY)
                        k if p.computed => match k.as_expression() {
                            Some(e) => match eval(e, sc, depth + 1)? {
                                Value::Str(s) => s,
                                Value::Num(n) => num_text(n),
                                _ => return unsupported(
                                    e.span().start,
                                    "a computed property key must evaluate to a string or a number",
                                ),
                            },
                            None => return unsupported(k.span().start, "computed property key"),
                        },
                        PropertyKey::StaticIdentifier(i) => i.name.to_string(),
                        PropertyKey::StringLiteral(s) => s.value.to_string(),
                        other => return unsupported(other.span().start, "computed property key"),
                    };
                match eval(&p.value, sc, depth + 1)? {
                    Value::Undef => {
                        map.remove(&key);
                    }
                    v => {
                        map.insert(key, v);
                    }
                }
            }
            Ok(Value::Obj(o.span.start, map))
        }
        Expression::StaticMemberExpression(m) => {
            let obj = eval(&m.object, sc, depth + 1)?;
            match (&obj, m.property.name.as_str()) {
                (Value::Obj(_, map), key) => map.get(key).cloned().map_or_else(
                    || unsupported(at, &format!("the object has no field `{key}`")),
                    Ok,
                ),
                (Value::Arr(items), "length") => Ok(Value::Num(items.len() as f64)),
                (Value::Str(s), "length") => Ok(Value::Num(s.chars().count() as f64)),
                _ => unsupported(
                    at,
                    "member access is supported on known objects and `.length`",
                ),
            }
        }
        Expression::ComputedMemberExpression(m) => {
            let obj = eval(&m.object, sc, depth + 1)?;
            let idx = eval(&m.expression, sc, depth + 1)?;
            match (&obj, &idx) {
                (Value::Arr(items), Value::Num(i)) if *i >= 0.0 && i.fract() == 0.0 => items
                    .get(*i as usize)
                    .cloned()
                    .map_or_else(|| unsupported(at, "array index out of range"), Ok),
                (Value::Str(s), Value::Num(i)) if *i >= 0.0 && i.fract() == 0.0 => s
                    .chars()
                    .nth(*i as usize)
                    .map(|c| Value::Str(c.to_string()))
                    .map_or_else(|| unsupported(at, "string index out of range"), Ok),
                (Value::Obj(_, map), Value::Str(k)) => map.get(k).cloned().map_or_else(
                    || unsupported(at, &format!("the object has no field `{k}`")),
                    Ok,
                ),
                _ => unsupported(
                    at,
                    "indexing is supported on known arrays/strings with a number and objects with a string",
                ),
            }
        }
        Expression::CallExpression(c) => eval_call(c, sc, depth),
        other => unsupported(
            other.span().start,
            "expression that is not a literal, helper call or library constructor",
        ),
    }
}

fn arg_expr<'a, 'b>(a: &'b Argument<'a>, at: u32) -> Result<&'b Expression<'a>, Unsupported> {
    match a {
        Argument::SpreadElement(_) => unsupported(at, "spread argument"),
        other => Ok(other.to_expression()),
    }
}

/// Run a helper body with `args` bound to its parameters.
fn call(
    f: &Callable<'_, '_>,
    args: Vec<Value>,
    sc: &Scope<'_, '_, '_>,
    depth: u32,
    at: u32,
    outer: Option<&Locals>,
) -> Result<Value, Unsupported> {
    let (params, arrow, body) = match f {
        Callable::Arrow(p, e) => (p, Some(*e), None),
        Callable::Body(p, b) => (p, None, Some(*b)),
    };
    // an inline callback sees the enclosing function's parameters and consts (closure)
    let mut locals = outer.cloned().unwrap_or_default();
    for (i, p) in params.iter().enumerate() {
        locals.insert(p.clone(), args.get(i).cloned().unwrap_or(Value::Undef));
    }
    if args.len() > params.len() {
        // extra arguments (like the index passed to `.map`) are ignored
    }
    let inner = Scope {
        globals: sc.globals,
        locals: &locals,
    };
    if let Some(e) = arrow {
        return eval(e, &inner, depth + 1);
    }
    let body = body.expect("either an expression or a body");
    for stmt in &body.statements {
        let inner = Scope {
            globals: sc.globals,
            locals: &locals,
        };
        match stmt {
            Statement::ReturnStatement(r) => {
                return match &r.argument {
                    Some(e) => eval(e, &inner, depth + 1),
                    None => unsupported(r.span.start, "a helper must return a value"),
                };
            }
            Statement::VariableDeclaration(d) if d.kind == VariableDeclarationKind::Const => {
                let mut new = Vec::new();
                for v in &d.declarations {
                    let (Some(id), Some(init)) = (v.id.get_binding_identifier(), &v.init) else {
                        return unsupported(
                            d.span.start,
                            "only `const name = expr` is supported in helpers",
                        );
                    };
                    new.push((id.name.to_string(), eval(init, &inner, depth + 1)?));
                }
                for (k, v) in new {
                    locals.insert(k, v);
                }
            }
            other => {
                return unsupported(
                    other.span().start,
                    "helpers may only contain `const` declarations and one `return`",
                )
            }
        }
    }
    unsupported(at, "a helper must end with `return <expression>`")
}

fn eval_call(
    c: &CallExpression<'_>,
    sc: &Scope<'_, '_, '_>,
    depth: u32,
) -> Result<Value, Unsupported> {
    let at = c.span.start;
    // `array.map(fn)` over a statically known array.
    if let Expression::StaticMemberExpression(m) = &c.callee {
        if let (Expression::Identifier(o), "from") = (&m.object, m.property.name.as_str()) {
            if o.name == "Array" {
                return eval_array_from(c, sc, depth);
            }
        }
        if let (Expression::Identifier(o), name) = (&m.object, m.property.name.as_str()) {
            if o.name == "Math" {
                return eval_math(name, c, sc, depth);
            }
        }
        return match m.property.name.as_str() {
            "map" | "filter" => eval_map(c, &m.object, sc, depth, m.property.name == "filter"),
            "join" => {
                let Value::Arr(items) = eval(&m.object, sc, depth + 1)? else {
                    return unsupported(at, "`.join` is supported on statically known arrays");
                };
                let sep = match c.arguments.first() {
                    Some(a) => as_text(&eval(arg_expr(a, at)?, sc, depth + 1)?, at)?,
                    None => ",".to_string(),
                };
                let parts: Result<Vec<String>, _> = items.iter().map(|v| as_text(v, at)).collect();
                Ok(Value::Str(parts?.join(&sep)))
            }
            "includes" => {
                let hay = eval(&m.object, sc, depth + 1)?;
                let Some(a) = c.arguments.first() else {
                    return unsupported(at, "`.includes` needs an argument");
                };
                let needle = eval(arg_expr(a, at)?, sc, depth + 1)?;
                match (&hay, &needle) {
                    (Value::Arr(items), _) => {
                        for it in items {
                            if same(it, &needle, at)? {
                                return Ok(Value::Bool(true));
                            }
                        }
                        Ok(Value::Bool(false))
                    }
                    (Value::Str(h), Value::Str(n)) => Ok(Value::Bool(h.contains(n.as_str()))),
                    _ => unsupported(at, "`.includes` is supported on arrays and strings"),
                }
            }
            other => unsupported(
                at,
                &format!(
                    "method call `.{other}` (supported: map, filter, join, includes, Array.from)"
                ),
            ),
        };
    }
    let Expression::Identifier(callee) = &c.callee else {
        return unsupported(at, "call to a non-identifier");
    };
    let name = callee.name.as_str();
    // User helpers shadow nothing: library constructors are matched only when no helper has the name.
    if let Some(Binding::Func(f)) = sc.globals.get(name) {
        let mut args = Vec::new();
        for a in &c.arguments {
            args.push(eval(arg_expr(a, at)?, sc, depth + 1)?);
        }
        return call(f, args, sc, depth, at, None);
    }
    let Some(arg) = c.arguments.first() else {
        return unsupported(at, "constructor call without argument");
    };
    let arg = eval(arg_expr(arg, at)?, sc, depth + 1)?;
    match (name, arg) {
        ("String", v) => Ok(Value::Str(as_text(&v, at)?)),
        ("Boolean", v) => Ok(Value::Bool(truthy(&v))),
        ("Number", Value::Num(n)) => Ok(Value::Num(n)),
        ("Number", Value::Str(s)) => s
            .trim()
            .parse::<f64>()
            .map(Value::Num)
            .or_else(|_| unsupported(at, &format!("`Number(\"{s}\")` is not a number"))),
        ("Number", Value::Bool(b)) => Ok(Value::Num(if b { 1.0 } else { 0.0 })),
        ("space" | "radius", Value::Num(n)) => Ok(Value::Num(n * 4.0)),
        ("color", Value::Str(s)) => Ok(Value::Str(s)),
        (
            "stack" | "row" | "text" | "button" | "input" | "toggle" | "select" | "progress"
            | "int" | "choice" | "val" | "image" | "icon" | "layer",
            Value::Obj(oat, mut map),
        ) => {
            map.insert("kind".into(), Value::Str(name.into()));
            Ok(Value::Obj(oat, map))
        }
        _ => unsupported(at, &format!("call to `{name}`")),
    }
}

/// `Math.floor|ceil|round|trunc|abs|min|max` over statically known numbers (SUI-SPEC-M-EVAL-BUILTINS).
fn eval_math(
    name: &str,
    c: &CallExpression<'_>,
    sc: &Scope<'_, '_, '_>,
    depth: u32,
) -> Result<Value, Unsupported> {
    let at = c.span.start;
    let mut nums = Vec::new();
    for a in &c.arguments {
        match eval(arg_expr(a, at)?, sc, depth + 1)? {
            Value::Num(n) => nums.push(n),
            _ => return unsupported(at, &format!("`Math.{name}` needs statically known numbers")),
        }
    }
    let one = |f: fn(f64) -> f64| match nums.as_slice() {
        [x] => Ok(Value::Num(f(*x))),
        _ => unsupported(at, &format!("`Math.{name}` takes one number")),
    };
    match name {
        "floor" => one(f64::floor),
        "ceil" => one(f64::ceil),
        // JavaScript rounds half up (towards +infinity), unlike Rust's `round`
        "round" => one(|x| (x + 0.5).floor()),
        "trunc" => one(f64::trunc),
        "abs" => one(f64::abs),
        "min" if !nums.is_empty() => Ok(Value::Num(nums.iter().cloned().fold(f64::INFINITY, f64::min))),
        "max" if !nums.is_empty() => Ok(Value::Num(nums.iter().cloned().fold(f64::NEG_INFINITY, f64::max))),
        _ => unsupported(
            at,
            "supported: Math.floor, ceil, round, trunc, abs, min, max (and String, Number, Boolean)",
        ),
    }
}

fn eval_map(
    c: &CallExpression<'_>,
    object: &Expression<'_>,
    sc: &Scope<'_, '_, '_>,
    depth: u32,
    filter: bool,
) -> Result<Value, Unsupported> {
    let at = c.span.start;
    let Value::Arr(items) = eval(object, sc, depth + 1)? else {
        return unsupported(
            at,
            "`.map`/`.filter` are supported on statically known arrays",
        );
    };
    let (callable, inline) = callback(c, sc, at)?;
    let outer = inline.then_some(sc.locals);
    let mut out = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        let r = call(
            &callable,
            vec![item.clone(), Value::Num(i as f64)],
            sc,
            depth + 1,
            at,
            outer,
        )?;
        if filter {
            if truthy(&r) {
                out.push(item);
            }
        } else {
            out.push(r);
        }
    }
    Ok(Value::Arr(out))
}

/// The callback argument of `.map`/`.filter`/`Array.from`: an inline function (which closes over
/// the enclosing locals) or a helper name. The flag says whether it is inline.
fn callback<'a, 'b>(
    c: &'b CallExpression<'a>,
    sc: &Scope<'_, 'a, 'b>,
    at: u32,
) -> Result<(Callable<'a, 'b>, bool), Unsupported> {
    let Some(first) = c.arguments.get(if is_array_from(c) { 1 } else { 0 }) else {
        return unsupported(at, "a function argument is needed");
    };
    let f = arg_expr(first, at)?;
    match (callable_from_expr(f), f) {
        (Some(cb), _) => Ok((cb, true)),
        (None, Expression::Identifier(id)) => match sc.globals.get(id.name.as_str()) {
            Some(Binding::Func(cb)) => Ok((cb.clone(), false)),
            _ => unsupported(f.span().start, "needs an inline function or a helper name"),
        },
        _ => unsupported(f.span().start, "needs an inline function or a helper name"),
    }
}

fn is_array_from(c: &CallExpression<'_>) -> bool {
    matches!(&c.callee, Expression::StaticMemberExpression(m)
        if m.property.name == "from" && matches!(&m.object, Expression::Identifier(o) if o.name == "Array"))
}

/// `Array.from({ length: n }, (_, i) => ...)` or `Array.from(array)`.
fn eval_array_from(
    c: &CallExpression<'_>,
    sc: &Scope<'_, '_, '_>,
    depth: u32,
) -> Result<Value, Unsupported> {
    let at = c.span.start;
    let Some(first) = c.arguments.first() else {
        return unsupported(at, "`Array.from` needs an argument");
    };
    let src = eval(arg_expr(first, at)?, sc, depth + 1)?;
    let items: Vec<Value> = match src {
        Value::Arr(items) => items,
        Value::Obj(_, m) => match m.get("length") {
            Some(Value::Num(n)) if *n >= 0.0 && *n <= 1000.0 => {
                vec![Value::Undef; *n as usize]
            }
            _ => {
                return unsupported(
                    at,
                    "`Array.from` needs an array or { length: n } (n <= 1000)",
                )
            }
        },
        _ => return unsupported(at, "`Array.from` needs an array or { length: n }"),
    };
    if c.arguments.len() < 2 {
        return Ok(Value::Arr(items));
    }
    let (callable, inline) = callback(c, sc, at)?;
    let outer = inline.then_some(sc.locals);
    let mut out = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        out.push(call(
            &callable,
            vec![item, Value::Num(i as f64)],
            sc,
            depth + 1,
            at,
            outer,
        )?);
    }
    Ok(Value::Arr(out))
}

/// Evaluate the first argument of a `machine(...)` call.
pub fn eval_machine_call(c: &CallExpression<'_>, env: &Env<'_, '_>) -> Result<Value, Unsupported> {
    STEPS.with(|s| s.set(0));
    let Some(arg) = c.arguments.first() else {
        return unsupported(c.span.start, "machine() without argument");
    };
    let empty = Locals::new();
    let sc = Scope {
        globals: env,
        locals: &empty,
    };
    eval(arg_expr(arg, c.span.start)?, &sc, 0)
}
