//! Staging: run the author's TypeScript for real, in a deterministic sandbox, and collect the
//! machines it declares (SUI-SPEC-STAGE, ADR 0006 / 0007).
//!
//! The author's file is plain TypeScript. It is instrumented (the source offset of every builder call and
//! state literal is passed along so diagnostics keep pointing at the author's text), stripped of types
//! with `oxc_transformer`, and executed in QuickJS with no `Date`, `eval`, `Function`, `Intl`, `Math.random`,
//! timers or host objects, a memory limit and a step budget. Its only output is the declared machines as
//! JSON, converted to the checker's [`Value`] tree. Nothing is evaluated "statically" any more.

use crate::value::Value;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, CallExpression, ExportDeclaration, ExportDefaultDeclaration, ExportNamedDeclaration,
    Expression, ImportDeclaration, ObjectPropertyKind, PropertyKey,
};
use oxc_ast_visit::{walk, Visit};
use oxc_codegen::Codegen;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType};
use oxc_transformer::{TransformOptions, Transformer};
use rquickjs::context::intrinsic;
use rquickjs::{Context, Runtime};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Builders whose call site offset is passed as a trailing argument.
const AT_BUILDERS: [&str; 17] = [
    "stack", "row", "text", "button", "input", "toggle", "select", "progress", "image", "icon",
    "layer", "machine", "list", "island", "canvas", "shape", "each",
];
/// Maximum interrupt callbacks (QuickJS calls it about every 10k operations): the step budget.
const STEP_BUDGET: u64 = 20_000;
const MEMORY_LIMIT: usize = 64 * 1024 * 1024;
const STACK_LIMIT: usize = 1024 * 1024;

/// Why staging failed, with the offset in the author's source when known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageError {
    pub message: String,
    pub offset: u32,
}

fn err<T>(message: impl Into<String>, offset: u32) -> Result<T, StageError> {
    Err(StageError {
        message: message.into(),
        offset,
    })
}

/// Edits applied to the author's source before execution: (start, end, replacement).
#[derive(Default)]
struct Instrument {
    edits: Vec<(u32, u32, String)>,
    problem: Option<StageError>,
}

impl<'a> Visit<'a> for Instrument {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(callee) = &it.callee {
            let name = callee.name.as_str();
            if AT_BUILDERS.contains(&name) {
                if let Some(first) = it.arguments.first() {
                    let at = match first {
                        Argument::ObjectExpression(o) => o.span.start,
                        other => other.span().start,
                    };
                    let last_end = it.arguments.last().map_or(it.span.end, |a| a.span().end);
                    self.edits.push((last_end, last_end, format!(", {at}")));
                }
                if name == "machine" {
                    if let Some(Argument::ObjectExpression(m)) = it.arguments.first() {
                        for p in &m.properties {
                            let ObjectPropertyKind::ObjectProperty(p) = p else {
                                continue;
                            };
                            let is_states = matches!(&p.key, PropertyKey::StaticIdentifier(k) if k.name == "states");
                            if let (true, Expression::ObjectExpression(states)) =
                                (is_states, &p.value)
                            {
                                for sp in &states.properties {
                                    if let ObjectPropertyKind::ObjectProperty(sp) = sp {
                                        if let Expression::ObjectExpression(st) = &sp.value {
                                            let at = st.span.start;
                                            self.edits.push((
                                                at + 1,
                                                at + 1,
                                                format!(" __at: {at},"),
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_export_declaration(&mut self, it: &ExportDeclaration<'a>) {
        // `export const x = ...` becomes `const x = ...`
        self.edits
            .push((it.span.start, it.declaration.span().start, String::new()));
        walk::walk_export_declaration(self, it);
    }

    fn visit_export_named_declaration(&mut self, it: &ExportNamedDeclaration<'a>) {
        self.problem.get_or_insert(StageError {
            message: "`export { ... }` lists are not supported; declare with `export const`".into(),
            offset: it.span.start,
        });
    }

    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        self.problem.get_or_insert(StageError {
            message: "`export default` is not supported in a staged screen".into(),
            offset: it.span.start,
        });
    }

    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        if it.source.value == "@safeui/ui" {
            // the builders are globals while staging
            self.edits.push((it.span.start, it.span.end, String::new()));
        } else {
            self.problem.get_or_insert(StageError {
                message: format!(
                    "`import` of `{}` is not available: staged screens have no modules, only the SafeUI builders as globals",
                    it.source.value
                ),
                offset: it.span.start,
            });
        }
    }
}

fn instrument(source: &str, program: &oxc_ast::ast::Program<'_>) -> Result<String, StageError> {
    let mut v = Instrument::default();
    v.visit_program(program);
    if let Some(p) = v.problem {
        return Err(p);
    }
    let mut edits = v.edits;
    // later edits first so earlier offsets stay valid; ties: insertion before replacement
    edits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut out = source.to_string();
    for (start, end, text) in edits {
        out.replace_range(start as usize..end as usize, &text);
    }
    Ok(out)
}

fn strip_types(file: &str, source: &str) -> Result<String, StageError> {
    let allocator = Allocator::default();
    let path = Path::new(file);
    let st = SourceType::from_path(path).unwrap_or_else(|_| SourceType::ts());
    let parsed = Parser::new(&allocator, source, st).parse();
    if let Some(e) = parsed.diagnostics.errors().next() {
        return err(
            format!("syntax error: {}", e.message),
            e.labels.first().map_or(0, |l| l.offset()),
        );
    }
    let mut program = parsed.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let _ = Transformer::new(&allocator, path, &TransformOptions::default())
        .build_with_scoping(scoping, &mut program);
    Ok(Codegen::new().build(&program).code)
}

const PRELUDE: &str = r#"
var __machines = [];
(function () { var dead = function () { throw new Error("eval and Function are not available in staged code"); }; globalThis.eval = dead; var F = Function; var P = Object.getPrototypeOf(function () {}); Object.defineProperty(P, "constructor", { value: dead }); globalThis.Function = dead; })();
var __mk = function (kind) { return function (p, at) { var r = Object.assign({ kind: kind }, p); if (at !== undefined) r._at = at; return r; }; };
var stack = __mk("stack"), row = __mk("row"), text = __mk("text"), button = __mk("button"), input = __mk("input"),
  toggle = __mk("toggle"), select = __mk("select"), progress = __mk("progress"), image = __mk("image"), icon = __mk("icon"),
  layer = __mk("layer"), island = __mk("island"), canvas = __mk("canvas"), shape = __mk("shape"), int = __mk("int"), choice = __mk("choice"), val = __mk("val");
var __fns = [];
var fn = function (f) { if (typeof f !== "function") throw new Error("fn() takes a function"); __fns.push(f); return { kind: "fn", id: __fns.length - 1 }; };
var __freeze = function (x) { if (x && typeof x === "object") { Object.freeze(x); Object.values(x).forEach(__freeze); } return x; };
var __call = function (id, args) {
  var f = __fns[id];
  if (f === undefined) throw new Error("no function " + id);
  var r = f.apply(null, __freeze(JSON.parse(args)));
  var s = JSON.stringify(r);
  if (s === undefined) throw new Error("the function returned undefined");
  return s;
};
var resource = function (p) { return Object.assign({ kind: "resource" }, p || {}); };
var fileInput = function (p) { return Object.assign({ kind: "file" }, p || {}); };
var socket = function (p) { return Object.assign({ kind: "socket" }, p || {}); };
var list = function (p, at) {
  var max = p.max;
  if (!(Number.isInteger(max) && max >= 1 && max <= 200)) throw new Error("list: max must be an integer in 1..=200");
  if (typeof p.count !== "string") throw new Error("list: count must name an int key in context");
  var gate = function (node, cond) { return Object.assign({}, node, { when: node.when ? { all: [node.when, cond] } : cond }); };
  var kids = [];
  var ok = p.resource ? { key: p.resource, is: "equals", value: "ok" } : null;
  var none = p.resource ? { key: p.resource, is: "equals", value: "empty" } : { key: p.count, is: "atMost", n: 0 };
  for (var i = 0; i < max; i++) {
    var more = { key: p.count, is: "atLeast", n: i + 1 };
    kids.push(gate(p.item(i), ok ? { all: [ok, more] } : more));
  }
  if (p.empty) kids.push(gate(p.empty, none));
  var r = Object.assign({ kind: "stack" }, p, { children: kids });
  r.listCount = p.count; r.listMax = max;
  delete r.item; delete r.empty; delete r.count; delete r.max; delete r.resource;
  if (at !== undefined) r._at = at;
  return r;
};
var nest = function (prefix, routes, shared) {
  return routes.map(function (r) {
    var path = r.path === "/" ? prefix : prefix + r.path;
    return Object.assign({}, shared, r, { path: path });
  });
};
var reorder = function (p, to) {
  var n = p.labels.length;
  if (!(Number.isInteger(n) && n >= 2 && n <= 8)) throw new Error("reorder: 2..=8 labels");
  var pos = function (i) { return p.id + "-" + i; };
  var gKey = p.id + "-g";
  var px = function (i) { return p.id + "-y" + i; };
  var positions = p.labels.map(function (_, i) { return pos(i); });
  var context = {}; context[gKey] = int({ value: 0, min: 0, max: n - 1 });
  var derived = {};
  var shapes = [];
  p.labels.forEach(function (label, i) {
    context[pos(i)] = int({ value: i, min: 0, max: n - 1 });
    derived[px(i)] = derive({ from: [pos(i)], min: 0, max: (n - 1) * p.rowHeight, fn: fn(function (c) { return c[pos(i)] * p.rowHeight; }) });
    shapes.push(shape({ id: p.id + "-row-" + i, form: "rect", x: 0, y: { key: px(i) }, w: p.width, h: p.rowHeight - 4, fill: "primary", label: label, arg: String(i), draggable: { y: pos(i), unit: p.rowHeight }, onGrab: p.id + "-grab", onMoved: p.id + "-moved" }));
  });
  var move = {
    reads: positions.concat([gKey]), writes: positions, distinct: true,
    fn: fn(function (c) {
      var g = c[gKey];
      var others = positions.map(function (_, i) { return i; }).filter(function (i) { return i !== g; }).sort(function (a, b) { return (c[pos(a)] - c[pos(b)]) || (a - b); });
      others.splice(c[pos(g)], 0, g);
      var out = {};
      others.forEach(function (item, slot) { out[pos(item)] = slot; });
      return out;
    }),
  };
  var grab = { reads: [], writes: [gKey], fn: fn(function (_c, a) { var o = {}; o[gKey] = Number(a); return o; }) };
  var on = {}; on[p.id + "-grab"] = { to: to, update: grab }; on[p.id + "-moved"] = { to: to, update: move };
  return { context: context, derived: derived, shapes: shapes, height: n * p.rowHeight, positions: positions, grabEvent: p.id + "-grab", movedEvent: p.id + "-moved", on: on };
};
var i18n = function (p) {
  var names = Object.keys(p.locales);
  if (names.length === 0) throw new Error("i18n: declare at least one locale");
  var first = names[0];
  var split = function (s) {
    var frags = [], found = [], rest = s, re = /\{([A-Za-z][A-Za-z0-9]*)\}/;
    for (var m = re.exec(rest); m !== null; m = re.exec(rest)) { frags.push(rest.slice(0, m.index)); found.push(m[1]); rest = rest.slice(m.index + m[0].length); }
    frags.push(rest);
    return { frags: frags, names: found };
  };
  var all = {};
  names.forEach(function (l) { Object.keys(p.locales[l]).forEach(function (k) { all[k] = true; }); });
  Object.keys(all).sort().forEach(function (k) {
    var ref = split(p.locales[first][k] === undefined ? "" : p.locales[first][k]);
    names.forEach(function (l) {
      var text = p.locales[l][k];
      if (text === undefined) throw new Error('i18n: the message "' + k + '" is missing in the locale "' + l + '"');
      var sp = split(text);
      if (sp.names.join(",") !== ref.names.join(",")) throw new Error('i18n: the message "' + k + '" has the placeholders [' + sp.names.join(", ") + '] in "' + l + '" but [' + ref.names.join(", ") + '] in "' + first + '"; keep the same placeholders in the same order (split a message whose word order differs into two)');
    });
  });
  return {
    locale: choice({ value: first, options: names }),
    tr: function (message, params) {
      params = params || {};
      var ref0 = p.locales[first][message];
      names.forEach(function (l) { if (p.locales[l][message] === undefined) throw new Error('i18n: unknown message "' + message + '"'); });
      var ref = split(ref0);
      ref.names.forEach(function (n) { if (params[n] === undefined) throw new Error('i18n: the message "' + message + '" needs the parameter "' + n + '"'); });
      var parts = [];
      for (var i = 0; i <= ref.names.length; i++) {
        var map = {};
        names.forEach(function (l) { map[l] = split(p.locales[l][message]).frags[i]; });
        if (Object.keys(map).some(function (l) { return map[l] !== ""; })) parts.push(val({ key: p.key, map: map }));
        if (ref.names[i] !== undefined) parts.push(params[ref.names[i]]);
      }
      return parts;
    },
  };
};
var each = function (p) {
  var max = p.max;
  if (!(Number.isInteger(max) && max >= 1 && max <= 200)) throw new Error("each: max must be an integer in 1..=200");
  if (typeof p.count !== "string") throw new Error("each: count must name an int key in context");
  var out = [];
  for (var i = 0; i < max; i++) {
    var node = p.item(i);
    var more = { key: p.count, is: "atLeast", n: i + 1 };
    var ok = p.resource ? { key: p.resource, is: "equals", value: "ok" } : null;
    var cond = ok ? { all: [ok, more] } : more;
    out.push(Object.assign({}, node, { when: node.when ? { all: [node.when, cond] } : cond, listCount: p.count, listMax: max }));
  }
  return out;
};
var derive = function (p) { return Object.assign({ kind: "derive" }, p); };
var t = { derive: derive, int: int, choice: choice, text: function (p) { return Object.assign({ kind: "string" }, p); } };
var space = function (n) { return n * 4; }, radius = function (n) { return n * 4; }, color = function (s) { return s; };
var machine = function (m, at) { var r = Object.assign({}, m); if (at !== undefined) r._at = at; __machines.push(r); return m; };
Object.defineProperty(Math, "random", { value: undefined });
"#;

/// Run `source` (TypeScript) and return the machines it declares, each as the checker's value tree.
pub fn stage(file: &str, source: &str) -> Result<Vec<Value>, StageError> {
    stage_session(file, source).map(|(v, _)| v)
}

/// Like [`stage`], but keeps the sandbox alive so the author's `fn(...)` functions can be run.
pub fn stage_session(file: &str, source: &str) -> Result<(Vec<Value>, Session), StageError> {
    let allocator = Allocator::default();
    let st = SourceType::from_path(Path::new(file)).unwrap_or_else(|_| SourceType::ts());
    let parsed = Parser::new(&allocator, source, st).parse();
    if let Some(e) = parsed.diagnostics.errors().next() {
        return err(
            format!("syntax error: {}", e.message),
            e.labels.first().map_or(0, |l| l.offset()),
        );
    }
    let instrumented = instrument(source, &parsed.program)?;
    let js = strip_types(file, &instrumented)?;
    let (json, session) = run_sandboxed(&js)?;
    let parsed: Json = Json::parse(&json).map_err(|m| StageError {
        message: format!("internal: staged output is not JSON: {m}"),
        offset: 0,
    })?;
    match parsed {
        Json::Arr(items) => Ok((items.into_iter().map(to_value).collect(), session)),
        _ => err("internal: staged output is not an array", 0),
    }
}

fn run_sandboxed(js: &str) -> Result<(String, Session), StageError> {
    let rt = Runtime::new().map_err(|e| StageError {
        message: format!("internal: cannot start the sandbox: {e}"),
        offset: 0,
    })?;
    rt.set_memory_limit(MEMORY_LIMIT);
    rt.set_max_stack_size(STACK_LIMIT);
    let steps = Arc::new(AtomicU64::new(0));
    let s2 = steps.clone();
    rt.set_interrupt_handler(Some(Box::new(move || {
        s2.fetch_add(1, Ordering::Relaxed) > STEP_BUDGET
    })));
    // The host needs Eval to run the script; the prelude then removes eval/Function from the script's reach.
    let ctx = Context::custom::<(
        intrinsic::Eval,
        intrinsic::RegExpCompiler,
        intrinsic::RegExp,
        intrinsic::Json,
        intrinsic::Proxy,
        intrinsic::MapSet,
        intrinsic::TypedArrays,
        intrinsic::Promise,
        intrinsic::BigInt,
        intrinsic::WeakRef,
    )>(&rt)
    .map_err(|e| StageError {
        message: format!("internal: cannot create the sandbox context: {e}"),
        offset: 0,
    })?;
    let source = format!(
        "{PRELUDE}\n(function () {{ \"use strict\";\n{js}\n}})();\nJSON.stringify(__machines);"
    );
    let json = ctx.with(|ctx| {
        ctx.eval::<String, _>(source.as_str()).map_err(|e| {
            let detail = exception_text(&ctx, e);
            let budget = steps.load(Ordering::Relaxed) > STEP_BUDGET;
            StageError {
                message: if budget {
                    "the script exceeded the step budget (an endless or very long loop?)".into()
                } else {
                    format!("the script threw: {detail}")
                },
                offset: 0,
            }
        })
    })?;
    Ok((
        json,
        Session {
            ctx,
            _rt: rt,
            steps,
        },
    ))
}

fn exception_text(ctx: &rquickjs::Ctx<'_>, e: rquickjs::Error) -> String {
    match e {
        rquickjs::Error::Exception => {
            let v = ctx.catch();
            v.as_exception()
                .map(|x| x.message().unwrap_or_default())
                .unwrap_or_else(|| format!("{v:?}"))
        }
        other => other.to_string(),
    }
}

/// The staging sandbox kept alive after staging so the checker can run the author's pure functions
/// (`fn(...)`) over declared domains (ADR 0008). Calls take and return JSON text.
pub struct Session {
    ctx: Context,
    _rt: Runtime,
    steps: Arc<AtomicU64>,
}

/// How strongly a function was verified: every input of the declared domain, or a sample of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Assurance {
    Proven,
    Sampled,
}

/// A function that broke a rule on one input: what was passed and what went wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub input: String,
    pub what: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnReport {
    pub assurance: Assurance,
    pub inputs_run: usize,
    pub violation: Option<Violation>,
}

impl Session {
    /// Call function `id` with `args` (a JSON array). Inputs are deep-frozen and the script runs in
    /// strict mode, so a function that mutates its input throws. The step budget is per call.
    pub fn call(&self, id: u32, args: &str) -> Result<String, String> {
        self.steps.store(0, Ordering::Relaxed);
        let src = format!("__call({id}, __args)");
        self.ctx.with(|ctx| {
            ctx.globals()
                .set("__args", args)
                .map_err(|e| format!("internal: {e}"))?;
            ctx.eval::<String, _>(src.as_str()).map_err(|e| {
                if self.steps.load(Ordering::Relaxed) > STEP_BUDGET {
                    "exceeded the step budget (an endless or very long loop?)".to_string()
                } else {
                    format!("threw: {}", exception_text(&ctx, e))
                }
            })
        })
    }

    /// Run function `id` over every input in `inputs` (each a JSON args array). A function must not
    /// throw, must return the same output when called twice, and `accept` (the schema check on the
    /// output, e.g. "inside the int's range") must hold. `exhaustive` says the inputs are the whole
    /// declared domain (proof) rather than a sample.
    pub fn check_fn(
        &self,
        id: u32,
        inputs: &[String],
        exhaustive: bool,
        accept: &dyn Fn(&str, &str) -> Option<String>,
    ) -> FnReport {
        let assurance = if exhaustive {
            Assurance::Proven
        } else {
            Assurance::Sampled
        };
        for (n, input) in inputs.iter().enumerate() {
            let bad = |what: String| FnReport {
                assurance,
                inputs_run: n + 1,
                violation: Some(Violation {
                    input: input.clone(),
                    what,
                }),
            };
            let first = match self.call(id, input) {
                Ok(o) => o,
                Err(e) => return bad(e),
            };
            match self.call(id, input) {
                Ok(second) if second == first => {}
                Ok(second) => {
                    return bad(format!(
                        "not deterministic: returned {first} and then {second} for the same input"
                    ))
                }
                Err(e) => return bad(e),
            }
            if let Some(why) = accept(input, &first) {
                return bad(format!("returned {first}: {why}"));
            }
        }
        FnReport {
            assurance,
            inputs_run: inputs.len(),
            violation: None,
        }
    }
}

// ---- a tiny JSON reader (the checker has no serde dependency) --------------------------------

#[derive(Debug)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn parse(s: &str) -> Result<Json, String> {
        let mut p = JsonParser {
            b: s.as_bytes(),
            i: 0,
        };
        let v = p.value()?;
        p.ws();
        if p.i != p.b.len() {
            return Err(format!("trailing data at {}", p.i));
        }
        Ok(v)
    }
}

struct JsonParser<'a> {
    b: &'a [u8],
    i: usize,
}

impl JsonParser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> Result<(), String> {
        self.ws();
        if self.b.get(self.i) == Some(&c) {
            self.i += 1;
            Ok(())
        } else {
            Err(format!("expected `{}` at {}", c as char, self.i))
        }
    }
    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.b.get(self.i) {
            Some(b'{') => {
                self.i += 1;
                let mut out = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Json::Obj(out));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    self.eat(b':')?;
                    out.push((k, self.value()?));
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Json::Obj(out));
                        }
                        _ => return Err(format!("bad object at {}", self.i)),
                    }
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut out = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Json::Arr(out));
                }
                loop {
                    out.push(self.value()?);
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Json::Arr(out));
                        }
                        _ => return Err(format!("bad array at {}", self.i)),
                    }
                }
            }
            Some(b'"') => Ok(Json::Str(self.string()?)),
            Some(b't') if self.b[self.i..].starts_with(b"true") => {
                self.i += 4;
                Ok(Json::Bool(true))
            }
            Some(b'f') if self.b[self.i..].starts_with(b"false") => {
                self.i += 5;
                Ok(Json::Bool(false))
            }
            Some(b'n') if self.b[self.i..].starts_with(b"null") => {
                self.i += 4;
                Ok(Json::Null)
            }
            Some(_) => {
                let start = self.i;
                while self.i < self.b.len()
                    && matches!(
                        self.b[self.i],
                        b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
                    )
                {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[start..self.i])
                    .ok()
                    .and_then(|s| s.parse::<f64>().ok())
                    .map(Json::Num)
                    .ok_or_else(|| format!("bad number at {start}"))
            }
            None => Err("unexpected end".into()),
        }
    }
    fn string(&mut self) -> Result<String, String> {
        self.ws();
        if self.b.get(self.i) != Some(&b'"') {
            return Err(format!("expected a string at {}", self.i));
        }
        self.i += 1;
        let mut out = String::new();
        let mut buf: Vec<u8> = Vec::new();
        loop {
            let Some(&c) = self.b.get(self.i) else {
                return Err("unterminated string".into());
            };
            self.i += 1;
            match c {
                b'"' => {
                    out.push_str(&String::from_utf8_lossy(&buf));
                    return Ok(out);
                }
                b'\\' => {
                    let Some(&e) = self.b.get(self.i) else {
                        return Err("bad escape".into());
                    };
                    self.i += 1;
                    match e {
                        b'n' => buf.push(b'\n'),
                        b't' => buf.push(b'\t'),
                        b'r' => buf.push(b'\r'),
                        b'b' => buf.push(8),
                        b'f' => buf.push(12),
                        b'u' => {
                            let hex =
                                std::str::from_utf8(self.b.get(self.i..self.i + 4).unwrap_or(&[]))
                                    .map_err(|_| "bad \\u escape")?;
                            let mut code =
                                u32::from_str_radix(hex, 16).map_err(|_| "bad \\u escape")?;
                            self.i += 4;
                            // surrogate pair
                            if (0xD800..0xDC00).contains(&code)
                                && self.b.get(self.i) == Some(&b'\\')
                                && self.b.get(self.i + 1) == Some(&b'u')
                            {
                                let lo = std::str::from_utf8(
                                    self.b.get(self.i + 2..self.i + 6).unwrap_or(&[]),
                                )
                                .ok()
                                .and_then(|h| u32::from_str_radix(h, 16).ok())
                                .unwrap_or(0);
                                if (0xDC00..0xE000).contains(&lo) {
                                    code = 0x10000 + ((code - 0xD800) << 10) + (lo - 0xDC00);
                                    self.i += 6;
                                }
                            }
                            let ch = char::from_u32(code).unwrap_or('\u{FFFD}');
                            let mut tmp = [0u8; 4];
                            buf.extend_from_slice(ch.encode_utf8(&mut tmp).as_bytes());
                        }
                        other => buf.push(other),
                    }
                }
                other => buf.push(other),
            }
        }
    }
}

/// `_at` (builder call or state literal offset) becomes the value's offset; `__at` likewise for states.
fn to_value(j: Json) -> Value {
    match j {
        Json::Null => Value::Undef,
        Json::Bool(b) => Value::Bool(b),
        Json::Num(n) => Value::Num(n),
        Json::Str(s) => Value::Str(s),
        Json::Arr(items) => Value::Arr(items.into_iter().map(to_value).collect()),
        Json::Obj(fields) => {
            let mut at = 0u32;
            let mut map = BTreeMap::new();
            for (k, v) in fields {
                if k == "_at" || k == "__at" {
                    if let Json::Num(n) = v {
                        at = n as u32;
                    }
                    continue;
                }
                if matches!(v, Json::Null) {
                    continue; // undefined properties are dropped (JSON turns NaN into null too)
                }
                map.insert(k, to_value(v));
            }
            Value::Obj(at, map)
        }
    }
}
