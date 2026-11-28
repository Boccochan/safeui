//! Diagnostic types shared by every SafeUI check.
//!
//! Spec: docs/spec/diagnostics.yaml. Output must be deterministic:
//! diagnostics are always sorted with [`sort_diagnostics`] before printing.

use serde::{Deserialize, Serialize};

/// Version of the JSON diagnostic schema. Bump on any breaking change.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    /// Cannot be decided deterministically; a human must look at it.
    NeedsReview,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Location {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Stable code such as `SUI0001`; must exist in docs/spec/diagnostics.yaml.
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub location: Location,
    pub expected: Option<String>,
    pub found: Option<String>,
    /// Concrete fix suggestion aimed at an AI agent.
    pub help: Option<String>,
    /// State transition path that reproduces a dynamic issue.
    pub repro_path: Vec<String>,
}

/// Sort into the canonical order so output is byte-identical across runs.
pub fn sort_diagnostics(diags: &mut [Diagnostic]) {
    diags.sort_by(|a, b| {
        (&a.location, &a.code, &a.message).cmp(&(&b.location, &b.code, &b.message))
    });
}

/// Process exit code: 0 pass, 1 any error, 2 only needs_review.
pub fn exit_code(diags: &[Diagnostic]) -> i32 {
    if diags.iter().any(|d| d.severity == Severity::Error) {
        1
    } else if diags.iter().any(|d| d.severity == Severity::NeedsReview) {
        2
    } else {
        0
    }
}

#[derive(Serialize)]
struct Report<'a> {
    schema_version: u32,
    diagnostics: &'a [Diagnostic],
}

/// Render the machine-readable report (SUI-SPEC-DIAG-JSON).
pub fn to_json(diags: &[Diagnostic]) -> String {
    let report = Report {
        schema_version: SCHEMA_VERSION,
        diagnostics: diags,
    };
    serde_json::to_string_pretty(&report).expect("diagnostics are always serializable")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(code: &str, sev: Severity, file: &str, line: u32) -> Diagnostic {
        Diagnostic {
            code: code.into(),
            severity: sev,
            message: "m".into(),
            location: Location {
                file: file.into(),
                line,
                column: 1,
            },
            expected: None,
            found: None,
            help: None,
            repro_path: vec![],
        }
    }

    #[test]
    fn exit_code_prioritises_errors_over_review() {
        // SUI-SPEC-DIAG-EXIT
        assert_eq!(exit_code(&[]), 0);
        let review = diag("SUI0001", Severity::NeedsReview, "a.ts", 1);
        assert_eq!(exit_code(std::slice::from_ref(&review)), 2);
        let err = diag("SUI0001", Severity::Error, "a.ts", 1);
        assert_eq!(exit_code(&[review, err]), 1);
    }

    #[test]
    fn sorting_is_canonical_regardless_of_input_order() {
        // SUI-SPEC-DIAG-ORDER
        let a = diag("SUI0001", Severity::Error, "a.ts", 2);
        let b = diag("SUI0001", Severity::Error, "a.ts", 1);
        let mut one = vec![a.clone(), b.clone()];
        let mut two = vec![b, a];
        sort_diagnostics(&mut one);
        sort_diagnostics(&mut two);
        assert_eq!(to_json(&one), to_json(&two));
    }

    #[test]
    fn json_report_carries_schema_version() {
        // SUI-SPEC-DIAG-JSON
        let json = to_json(&[]);
        assert!(json.contains("\"schema_version\": 1"));
    }
}
