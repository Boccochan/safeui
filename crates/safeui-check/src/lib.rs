//! T0/T1 static checks over TypeScript sources (see docs/spec/core.yaml, check rules).

pub mod contrast;
pub mod explain;
pub mod fn_check;
pub mod machine_check;
pub mod model;
pub mod route;
pub mod schema;
pub mod sim;
pub mod stage;
pub mod value;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, CallExpression, Expression, IdentifierReference, ObjectProperty, PropertyKey,
};
use oxc_ast_visit::{walk, Visit};
use oxc_parser::Parser;
use oxc_span::SourceType;
use safeui_diag::{sort_diagnostics, Diagnostic, Location, Severity};
use safeui_rules::Rules;

/// Check one file's source text. `file` is only used for reporting and to pick the dialect.
pub fn check_source(file: &str, source: &str, rules: &Rules) -> Vec<Diagnostic> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(file).unwrap_or_else(|_| SourceType::ts());
    let parsed = Parser::new(&allocator, source, source_type).parse();

    let mut out = Vec::new();
    for err in parsed.diagnostics.errors() {
        let offset = err.labels.first().map_or(0, |l| l.offset());
        out.push(Diagnostic {
            code: "SUI0000".into(),
            severity: Severity::Error,
            message: format!("syntax error: {}", err.message),
            location: locate(file, source, offset),
            expected: None,
            found: None,
            help: Some("fix the syntax error; no other checks ran on this file".into()),
            repro_path: vec![],
        });
    }
    if !out.is_empty() {
        sort_diagnostics(&mut out);
        return out;
    }

    let mut v = Checker {
        file,
        source,
        rules,
        first_machine: None,
        out,
        _p: std::marker::PhantomData,
    };
    v.visit_program(&parsed.program);
    v.check_staged_machines();
    sort_diagnostics(&mut v.out);
    v.out
}

pub(crate) fn locate(file: &str, source: &str, offset: u32) -> Location {
    let offset = (offset as usize).min(source.len());
    let before = &source[..offset];
    let line = before.matches('\n').count() as u32 + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let column = source[line_start..offset].chars().count() as u32 + 1;
    Location {
        file: file.into(),
        line,
        column,
    }
}

struct Checker<'r, 'p> {
    file: &'r str,
    source: &'r str,
    rules: &'r Rules,
    first_machine: Option<u32>,
    out: Vec<Diagnostic>,
    _p: std::marker::PhantomData<&'p ()>,
}

impl Checker<'_, '_> {
    fn push(
        &mut self,
        code: &str,
        offset: u32,
        message: String,
        expected: Option<String>,
        found: Option<String>,
        help: String,
    ) {
        self.out.push(Diagnostic {
            code: code.into(),
            severity: Severity::Error,
            message,
            location: locate(self.file, self.source, offset),
            expected,
            found,
            help: Some(help),
            repro_path: vec![],
        });
    }
}

impl<'a> Visit<'a> for Checker<'_, '_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if matches!(&it.callee, Expression::Identifier(c) if c.name == "machine") {
            self.first_machine.get_or_insert(it.span.start);
        }
        if let Expression::Identifier(callee) = &it.callee {
            match (callee.name.as_str(), it.arguments.first()) {
                ("color", Some(Argument::StringLiteral(lit)))
                    if !self.rules.palette.iter().any(|p| p == lit.value.as_str()) =>
                {
                    // SUI-SPEC-CHECK-COLOR
                    let allowed = self.rules.palette.join(", ");
                    self.push(
                        "SUI0001",
                        lit.span.start,
                        format!("color `{}` is not in the palette", lit.value),
                        Some(format!("one of: {allowed}")),
                        Some(lit.value.to_string()),
                        format!("use one of the palette names: {allowed}"),
                    );
                }
                ("space", Some(Argument::NumericLiteral(lit)))
                    if !self
                        .rules
                        .space_steps
                        .iter()
                        .any(|s| f64::from(*s) == lit.value) =>
                {
                    // SUI-SPEC-CHECK-SPACE
                    let allowed = join_steps(&self.rules.space_steps);
                    self.push(
                        "SUI0002",
                        lit.span.start,
                        format!("space step {} is not in the scale", lit.value),
                        Some(format!("one of: {allowed}")),
                        Some(lit.value.to_string()),
                        format!("use one of the allowed steps: {allowed}"),
                    );
                }
                ("radius", Some(Argument::NumericLiteral(lit)))
                    if !self
                        .rules
                        .radius_steps
                        .iter()
                        .any(|s| f64::from(*s) == lit.value) =>
                {
                    // SUI-SPEC-CHECK-RADIUS
                    let allowed = join_steps(&self.rules.radius_steps);
                    self.push(
                        "SUI0113",
                        lit.span.start,
                        format!("radius step {} is not in the scale", lit.value),
                        Some(format!("one of: {allowed}")),
                        Some(lit.value.to_string()),
                        format!("use one of the allowed steps: {allowed}"),
                    );
                }
                _ => {}
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if self
            .rules
            .forbidden_apis
            .iter()
            .any(|f| f == it.name.as_str())
        {
            // SUI-SPEC-CHECK-API
            self.push(
                "SUI0003",
                it.span.start,
                format!("`{}` is forbidden", it.name),
                None,
                Some(it.name.to_string()),
                "remove it; express state changes as statechart transitions and side effects as declared commands".into(),
            );
        }
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        let name = match &it.key {
            PropertyKey::StaticIdentifier(id) => Some(id.name.as_str()),
            PropertyKey::StringLiteral(s) => Some(s.value.as_str()),
            _ => None,
        };
        if let Some(name) = name {
            if self.rules.forbidden_props.iter().any(|f| f == name) {
                // SUI-SPEC-CHECK-PROP
                self.push(
                    "SUI0004",
                    it.span.start,
                    format!("property `{name}` is forbidden"),
                    None,
                    Some(name.to_string()),
                    "express styling only with token-typed props (color(), space()); raw CSS is not allowed".into(),
                );
            }
        }
        walk::walk_object_property(self, it);
    }
}

impl Checker<'_, '_> {
    /// SUI0140: run the scenarios a machine declares (SUI-SPEC-M-SCENARIO).
    fn run_scenarios(&self, m: &model::Machine, session: &stage::Session) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        for sc in &m.scenarios {
            if let Err(f) = sim::run(m, Some(session), sc) {
                out.push(Diagnostic {
                    code: "SUI0140".into(),
                    severity: Severity::Error,
                    message: format!(
                        "scenario `{}` fails at step {} ({}): {}",
                        f.scenario,
                        f.step,
                        f.trace.last().cloned().unwrap_or_default(),
                        f.message
                    ),
                    location: locate(self.file, self.source, m.offset),
                    expected: None,
                    found: None,
                    help: Some("fix the machine so the scenario holds, or fix the scenario if it describes something that should not happen".into()),
                    repro_path: f.trace,
                });
            }
        }
        out
    }

    /// SUI-SPEC-STAGE: run the file in the staging sandbox and check every machine it declares.
    fn check_staged_machines(&mut self) {
        let Some(first) = self.first_machine else {
            return;
        };
        let (values, session) = match stage::stage_session(self.file, self.source) {
            Ok(v) => v,
            Err(e) => {
                self.out.push(Diagnostic {
                    code: "SUI0130".into(),
                    severity: Severity::Error,
                    message: format!("staging failed: {}", e.message),
                    location: locate(self.file, self.source, if e.offset == 0 { first } else { e.offset }),
                    expected: Some("a script that runs deterministically and declares machines with machine({...})".into()),
                    found: Some(e.message),
                    help: Some("fix the exception or remove the ambient API (Date, eval, Function, Math.random, Intl, timers are not available while staging); inputs must be declared data".into()),
                    repro_path: vec![],
                });
                return;
            }
        };
        for v in &values {
            match model::machine_from_value(v) {
                Ok(mut m) => {
                    fn_check::apply_derived_initials(&mut m, &session);
                    self.out.extend(fn_check::check_derived(self.file, self.source, &mut m, &session));
                    let d = machine_check::check_machine(self.file, self.source, self.rules, &m);
                    // every extra screen size (SUI-SPEC-M-VIEWPORTS): what is new there is reported with the size
                    let known: std::collections::BTreeSet<(String, String)> = d
                        .iter()
                        .map(|x| (x.code.clone(), x.message.clone()))
                        .collect();
                    self.out.extend(d);
                    // every theme: the contrast rules must hold with its colours (SUI-SPEC-M-THEMES)
                    for (name, th) in &self.rules.themes {
                        let mut r = self.rules.clone();
                        r.colors.extend(th.colors.clone());
                        r.themes.clear();
                        let page = th.page.as_deref().unwrap_or(contrast::PAGE_BACKGROUND);
                        let text = th.text.as_deref().unwrap_or(contrast::DEFAULT_TEXT);
                        let known: std::collections::BTreeSet<(String, String)> =
                            machine_check::check_contrast(self.file, self.source, self.rules, &m)
                                .iter()
                                .map(|x| (x.code.clone(), x.message.clone()))
                                .collect();
                        for mut x in machine_check::check_contrast_on(self.file, self.source, &r, &m, page, text) {
                            if known.contains(&(x.code.clone(), x.message.clone())) {
                                continue;
                            }
                            x.message = format!("[theme {name}] {}", x.message);
                            x.repro_path.insert(0, format!("theme: {name}"));
                            self.out.push(x);
                        }
                    }
                    for vp in &self.rules.viewports {
                        let mut r = self.rules.clone();
                        r.viewport = *vp;
                        r.viewports.clear();
                        for mut x in machine_check::check_machine(self.file, self.source, &r, &m) {
                            if known.contains(&(x.code.clone(), x.message.clone())) {
                                continue;
                            }
                            x.message = format!("[{}x{}] {}", vp.width, vp.height, x.message);
                            x.repro_path.insert(0, format!("viewport: {}x{}", vp.width, vp.height));
                            self.out.push(x);
                        }
                    }
                    self.out.extend(self.run_scenarios(&m, &session));
                    self.out.extend(route::check_routes(self.file, self.source, &m));
                    self.out.extend(schema::check_schemas(self.file, self.source, &m));
                    self.out.extend(fn_check::check_storage(self.file, self.source, &m, &session));
                    self.out.extend(fn_check::check_sockets(self.file, self.source, &m, &session));
                    self.out.extend(fn_check::check_updates(self.file, self.source, &m, &session));
                    self.out.extend(fn_check::check_route_guards(self.file, self.source, &m, &session));
                    self.out.extend(fn_check::check_fn_sets(self.file, self.source, &m, &session));
                }
                Err(u) => self.out.push(Diagnostic {
                    code: "SUI0105".into(),
                    severity: Severity::NeedsReview,
                    message: format!("machine could not be analysed: {}", u.what),
                    location: locate(self.file, self.source, if u.offset == 0 { first } else { u.offset }),
                    expected: Some("a machine built from the SafeUI vocabulary".into()),
                    found: Some(u.what),
                    help: Some("fix the declaration so it matches the machine schema, or have a human review this machine".into()),
                    repro_path: vec![],
                }),
            }
        }
    }
}

fn join_steps(steps: &[u32]) -> String {
    steps
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Predicted layout of every statically analysable machine in `source` (SUI-SPEC-ORACLE).
pub fn machine_layouts(file: &str, source: &str, rules: &Rules) -> Vec<machine_check::StateLayout> {
    staged_machines(file, source)
        .unwrap_or_default()
        .iter()
        .flat_map(|m| machine_check::layouts(m, rules))
        .collect()
}

/// MSW handlers for the resources of a file whose contract declares a request and its responses
/// (SUI-SPEC-M-MSW). The text is a pure function of the declarations: sorted, no timestamps.
pub fn msw_module(file: &str, source: &str) -> String {
    let mut out = String::from(
        "// generated by `safeui msw` (SUI-SPEC-M-MSW): do not edit\nimport { http, HttpResponse } from \"msw\";\n\n",
    );
    let mut table = String::new();
    let mut handlers = String::new();
    let mut machines = staged_machines(file, source).unwrap_or_default();
    machines.sort_by(|a, b| a.id.cmp(&b.id));
    for m in &machines {
        for (res, spec) in &m.resources {
            let Some((method, path)) = &spec.request else {
                continue;
            };
            let key = format!("{}.{res}", m.id);
            table.push_str(&format!("  {:?}: {{\n", key));
            for (outcome, (status, body)) in &spec.responses {
                table.push_str(&format!("    {outcome:?}: [{status}, {body}],\n"));
            }
            table.push_str("  },\n");
            handlers.push_str(&format!(
                "    http.{}({:?}, () => {{\n      const [status, body] = responses[{:?}][outcomes[{:?}] ?? \"ok\"];\n      return HttpResponse.json(body, {{ status }});\n    }}),\n",
                method.to_lowercase(),
                path,
                key,
                key
            ));
        }
    }
    out.push_str(&format!("export const responses = {{\n{table}}};\n\n"));
    out.push_str(&format!(
        "/** Handlers for a scenario: `outcomes` names the outcome each resource answers with (default \"ok\"). */\nexport const handlersFor = (outcomes = {{}}) => [\n{handlers}  ];\n"
    ));
    out
}

/// One island of a file, for the trust report (SUI-SPEC-M-ISLAND).
#[derive(Debug, Clone, PartialEq)]
pub struct IslandInfo {
    pub machine: String,
    pub state: String,
    pub id: String,
    pub component: String,
    pub role: String,
    pub events: Vec<String>,
    pub tested: Option<String>,
}

/// Every island the file declares, sorted: the part of the app that is trusted rather than verified.
pub fn trust_report(file: &str, source: &str) -> Vec<IslandInfo> {
    fn walk(n: &model::Node, f: &mut dyn FnMut(&model::Node)) {
        f(n);
        for c in &n.children {
            walk(c, f);
        }
    }
    let mut out = Vec::new();
    for m in staged_machines(file, source).unwrap_or_default() {
        for (state, s) in &m.states {
            walk(&s.view, &mut |n| {
                if let Some(i) = &n.island {
                    out.push(IslandInfo {
                        machine: m.id.clone(),
                        state: state.clone(),
                        id: n.id.clone(),
                        component: i.component.clone(),
                        role: i.role.clone(),
                        events: i.events.clone(),
                        tested: i.tested.clone(),
                    });
                }
            });
        }
    }
    out.sort_by(|a, b| (&a.machine, &a.state, &a.id).cmp(&(&b.machine, &b.state, &b.id)));
    out
}

/// Machines declared by running `source` in the staging sandbox (SUI-SPEC-STAGE).
pub fn staged_machines(file: &str, source: &str) -> Result<Vec<model::Machine>, stage::StageError> {
    let (values, session) = stage::stage_session(file, source)?;
    values
        .iter()
        .map(|v| {
            let mut m = model::machine_from_value(v).map_err(|u| stage::StageError {
                message: u.what,
                offset: u.offset,
            })?;
            fn_check::apply_derived_initials(&mut m, &session);
            Ok(m)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        safeui_rules::parse(
            "version: 1\npalette: [primary, surface]\nspace_steps: [0, 1, 2]\nforbidden_apis: [useEffect, setTimeout, document]\nforbidden_props: [style, className]\n",
        )
        .unwrap()
    }

    fn codes(src: &str) -> Vec<String> {
        check_source("a.ts", src, &rules())
            .into_iter()
            .map(|d| d.code)
            .collect()
    }

    #[test]
    fn clean_source_passes() {
        assert!(codes("const a = color('primary'); const b = space(2);").is_empty());
    }

    #[test]
    fn color_outside_palette() {
        // SUI-SPEC-CHECK-COLOR
        let d = check_source("a.ts", "\n  color('hotpink');", &rules());
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].code, "SUI0001");
        assert_eq!((d[0].location.line, d[0].location.column), (2, 9));
        assert_eq!(d[0].expected.as_deref(), Some("one of: primary, surface"));
    }

    #[test]
    fn space_outside_scale() {
        // SUI-SPEC-CHECK-SPACE
        assert_eq!(codes("space(5);"), vec!["SUI0002"]);
    }

    #[test]
    fn forbidden_apis() {
        // SUI-SPEC-CHECK-API
        assert_eq!(
            codes("useEffect(() => {}); setTimeout(f, 1); document.title;"),
            vec!["SUI0003", "SUI0003", "SUI0003"]
        );
    }

    #[test]
    fn forbidden_props() {
        // SUI-SPEC-CHECK-PROP
        assert_eq!(
            codes("x({ style: 1, 'className': 2 });"),
            vec!["SUI0004", "SUI0004"]
        );
    }

    #[test]
    fn syntax_errors_are_reported_and_stop_other_checks() {
        // SUI-SPEC-CHECK-SYNTAX
        let c = codes("color('hotpink'; ");
        assert!(!c.is_empty() && c.iter().all(|x| x == "SUI0000"));
    }
}
