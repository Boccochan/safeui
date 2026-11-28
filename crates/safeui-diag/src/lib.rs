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

/// SARIF 2.1.0 report (SUI-SPEC-DIAG-SARIF) for GitHub code scanning.
pub fn to_sarif(diags: &[Diagnostic]) -> String {
    let results: Vec<serde_json::Value> = diags
        .iter()
        .map(|d| {
            let level = match d.severity {
                Severity::Error => "error",
                Severity::NeedsReview | Severity::Warning => "warning",
            };
            let mut text = d.message.clone();
            if let Some(h) = &d.help {
                text.push_str(&format!(" Help: {h}"));
            }
            serde_json::json!({
                "ruleId": d.code,
                "level": level,
                "message": {"text": text},
                "properties": {"needsReview": d.severity == Severity::NeedsReview, "reproPath": d.repro_path},
                "locations": [{"physicalLocation": {
                    "artifactLocation": {"uri": d.location.file},
                    "region": {"startLine": d.location.line, "startColumn": d.location.column}
                }}]
            })
        })
        .collect();
    serde_json::json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{"tool": {"driver": {"name": "safeui"}}, "results": results}]
    })
    .to_string()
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
    fn sarif_maps_severity_and_location() {
        // SUI-SPEC-DIAG-SARIF
        let d = diag("SUI0100", Severity::NeedsReview, "a.ts", 3);
        let v: serde_json::Value = serde_json::from_str(&to_sarif(&[d])).unwrap();
        let r = &v["runs"][0]["results"][0];
        assert_eq!(v["version"], "2.1.0");
        assert_eq!(r["level"], "warning");
        assert_eq!(r["properties"]["needsReview"], true);
        assert_eq!(
            r["locations"][0]["physicalLocation"]["region"]["startLine"],
            3
        );
    }

    #[test]
    fn json_report_carries_schema_version() {
        // SUI-SPEC-DIAG-JSON
        let json = to_json(&[]);
        assert!(json.contains("\"schema_version\": 1"));
    }
}
