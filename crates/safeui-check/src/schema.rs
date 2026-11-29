//! JSON Schema (2020-12 and earlier drafts, through the pinned `jsonschema` crate) for the bodies of declared
//! responses (SUI-SPEC-M-SCHEMA). A response may carry `schema`; the declared example `body` must satisfy it,
//! the schema must be valid, and contract tests validate recorded traffic against it at full fidelity.

use crate::locate;
use crate::model::Machine;
use safeui_diag::{Diagnostic, Severity};

/// Errors of `instance` (JSON text) against `schema` (JSON text): empty when valid; a message beginning
/// `invalid schema:` when the schema itself is unusable. Deterministic: errors are sorted.
pub fn validate(schema: &str, instance: &str) -> Vec<String> {
    let Ok(schema) = serde_json::from_str::<serde_json::Value>(schema) else {
        return vec!["invalid schema: not JSON".into()];
    };
    let Ok(instance) = serde_json::from_str::<serde_json::Value>(instance) else {
        return vec!["the body is not JSON".into()];
    };
    let validator = match jsonschema::validator_for(&schema) {
        Ok(v) => v,
        Err(e) => return vec![format!("invalid schema: {e}")],
    };
    let mut errors: Vec<String> = validator
        .iter_errors(&instance)
        .map(|e| format!("{}: {e}", e.instance_path()))
        .collect();
    errors.sort();
    errors
}

/// SUI0157: a declared response whose example body breaks its own schema, or whose schema is invalid.
pub fn check_schemas(file: &str, source: &str, m: &Machine) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (res, spec) in &m.resources {
        for (outcome, schema) in &spec.schemas {
            let body = spec
                .responses
                .get(outcome)
                .map_or("null", |(_, b)| b.as_str());
            let errors = validate(schema, body);
            if let Some(first) = errors.first() {
                out.push(Diagnostic {
                    code: "SUI0157".into(),
                    severity: Severity::Error,
                    message: format!(
                        "resource `{res}`, outcome `{outcome}`: the example body does not satisfy its schema ({first})"
                    ),
                    location: locate(file, source, m.offset),
                    expected: None,
                    found: Some(body.to_string()),
                    help: Some("fix the example body or the schema; the example is what the mocks and scenarios serve".into()),
                    repro_path: vec![],
                });
            }
        }
    }
    out
}
