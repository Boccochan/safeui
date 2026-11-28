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
    Declaration, Expression, Function, FunctionBody, ObjectPropertyKind, Program, PropertyKey,
    Statement, VariableDeclarationKind,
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
        _ => unsupported(at, "an object or array cannot be turned into text"),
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
                _ => unsupported(
                    at,
                    "only string/number `+`, number `-` and `*` are supported",
                ),
            }
        }
        Expression::ConditionalExpression(c) => match eval(&c.test, sc, depth + 1)? {
            Value::Bool(true) => eval(&c.consequent, sc, depth + 1),
            Value::Bool(false) => eval(&c.alternate, sc, depth + 1),
            _ => unsupported(
                c.test.span().start,
                "a condition must be a statically known boolean",
            ),
        },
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
                let ObjectPropertyKind::ObjectProperty(p) = p else {
                    return unsupported(o.span.start, "spread in object");
                };
                let key = match &p.key {
                    PropertyKey::StaticIdentifier(i) => i.name.to_string(),
                    PropertyKey::StringLiteral(s) => s.value.to_string(),
                    other => return unsupported(other.span().start, "computed property key"),
                };
                map.insert(key, eval(&p.value, sc, depth + 1)?);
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
) -> Result<Value, Unsupported> {
    let (params, arrow, body) = match f {
        Callable::Arrow(p, e) => (p, Some(*e), None),
        Callable::Body(p, b) => (p, None, Some(*b)),
    };
    let mut locals = Locals::new();
    for (i, p) in params.iter().enumerate() {
        locals.insert(
            p.clone(),
            args.get(i).cloned().unwrap_or(Value::Bool(false)),
        );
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
        if m.property.name == "map" {
            return eval_map(c, &m.object, sc, depth);
        }
        return unsupported(at, &format!("method call `.{}`", m.property.name));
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
        return call(f, args, sc, depth, at);
    }
    let Some(arg) = c.arguments.first() else {
        return unsupported(at, "constructor call without argument");
    };
    let arg = eval(arg_expr(arg, at)?, sc, depth + 1)?;
    match (name, arg) {
        ("space" | "radius", Value::Num(n)) => Ok(Value::Num(n * 4.0)),
        ("color", Value::Str(s)) => Ok(Value::Str(s)),
        (
            "stack" | "row" | "text" | "button" | "input" | "toggle" | "select" | "progress"
            | "int" | "choice" | "val" | "layer",
            Value::Obj(oat, mut map),
        ) => {
            map.insert("kind".into(), Value::Str(name.into()));
            Ok(Value::Obj(oat, map))
        }
        _ => unsupported(at, &format!("call to `{name}`")),
    }
}

fn eval_map(
    c: &CallExpression<'_>,
    object: &Expression<'_>,
    sc: &Scope<'_, '_, '_>,
    depth: u32,
) -> Result<Value, Unsupported> {
    let at = c.span.start;
    let Value::Arr(items) = eval(object, sc, depth + 1)? else {
        return unsupported(at, "`.map` is supported on statically known arrays");
    };
    let Some(first) = c.arguments.first() else {
        return unsupported(at, "`.map` needs a function argument");
    };
    let f = arg_expr(first, at)?;
    let callable = match (callable_from_expr(f), f) {
        (Some(cb), _) => cb,
        (None, Expression::Identifier(id)) => match sc.globals.get(id.name.as_str()) {
            Some(Binding::Func(cb)) => cb.clone(),
            _ => {
                return unsupported(
                    f.span().start,
                    "`.map` needs an inline function or a helper name",
                )
            }
        },
        _ => {
            return unsupported(
                f.span().start,
                "`.map` needs an inline function or a helper name",
            )
        }
    };
    let mut out = Vec::new();
    for (i, item) in items.into_iter().enumerate() {
        out.push(call(
            &callable,
            vec![item, Value::Num(i as f64)],
            sc,
            depth + 1,
            at,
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
