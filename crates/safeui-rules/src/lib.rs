//! rules.yaml schema (spec: docs/spec/rules.yaml-schema, SUI-SPEC-RULES-SCHEMA).
//!
//! Unknown fields are rejected so an AI agent's typos fail loudly instead of
//! silently disabling a rule.

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub version: u32,
    /// Allowed names for `color("...")`.
    pub palette: Vec<String>,
    /// Allowed steps for `space(n)`.
    pub space_steps: Vec<u32>,
    /// Identifiers that must not appear (effects, timers, DOM access).
    pub forbidden_apis: Vec<String>,
    /// Object property names that must not appear (raw styling).
    pub forbidden_props: Vec<String>,
    /// Allowed layer names, lowest to highest. Empty means any name is accepted.
    #[serde(default)]
    pub layers: Vec<String>,
    /// Viewport used by layout checks (SUI-SPEC-RULES-VIEWPORT).
    #[serde(default)]
    pub viewport: Viewport,
    /// More screen sizes every screen must also fit (SUI-SPEC-M-VIEWPORTS); `viewport` stays the primary one.
    #[serde(default)]
    pub viewports: Vec<Viewport>,
    /// Alternative colour sets (dark mode, high contrast); every contrast rule must hold in each (SUI-SPEC-M-THEMES).
    #[serde(default)]
    pub themes: std::collections::BTreeMap<String, ThemeRules>,
    /// Upper bound on nodes in one state's view, `when` conditions included (SUI-SPEC-M-BUDGET); unset means no limit.
    #[serde(default)]
    pub max_nodes: Option<u32>,
    /// Upper bound on islands per machine (SUI-SPEC-M-ISLAND); unset means no limit.
    #[serde(default)]
    pub max_islands: Option<u32>,
    /// Optional palette name -> CSS hex colour used by renderers (SUI-SPEC-RULES-COLORS).
    #[serde(default)]
    pub colors: std::collections::BTreeMap<String, String>,
    /// Allowed image assets: name -> https URL or relative path (SUI-SPEC-M-IMAGE).
    #[serde(default)]
    pub assets: std::collections::BTreeMap<String, String>,
    /// Minimum WCAG contrast ratio for text and button labels (SUI-SPEC-CONTRAST).
    #[serde(default = "default_min_contrast")]
    pub min_contrast: f64,
    /// Allowed steps for `radius(n)` (one step = 4px). Default 0-4 (SUI-SPEC-CHECK-RADIUS).
    #[serde(default = "default_radius_steps")]
    pub radius_steps: Vec<u32>,
}

fn default_min_contrast() -> f64 {
    4.5
}

fn default_radius_steps() -> Vec<u32> {
    vec![0, 1, 2, 3, 4]
}

/// One theme: colours that override `colors`, the page background and the default text colour.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeRules {
    #[serde(default)]
    pub colors: std::collections::BTreeMap<String, String>,
    /// Page background (default #ffffff).
    pub page: Option<String>,
    /// Colour of text that names none (default #000000).
    pub text: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
}

impl Default for Viewport {
    fn default() -> Self {
        Viewport {
            width: 360,
            height: 640,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RulesError {
    Parse(String),
    UnsupportedVersion(u32),
}

impl std::fmt::Display for RulesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RulesError::Parse(m) => write!(f, "invalid rules.yaml: {m}"),
            RulesError::UnsupportedVersion(v) => {
                write!(f, "unsupported rules.yaml version {v}, expected 1")
            }
        }
    }
}

pub fn parse(yaml: &str) -> Result<Rules, RulesError> {
    let rules: Rules = serde_yaml::from_str(yaml).map_err(|e| RulesError::Parse(e.to_string()))?;
    if rules.version != 1 {
        return Err(RulesError::UnsupportedVersion(rules.version));
    }
    Ok(rules)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = "version: 1\npalette: [primary]\nspace_steps: [0, 1]\nforbidden_apis: [useEffect]\nforbidden_props: [style]\n";

    #[test]
    fn parses_valid_rules() {
        // SUI-SPEC-RULES-SCHEMA
        let r = parse(OK).unwrap();
        assert_eq!(r.palette, vec!["primary"]);
        assert_eq!(r.space_steps, vec![0, 1]);
    }

    #[test]
    fn rejects_unknown_fields_and_bad_version() {
        // SUI-SPEC-RULES-SCHEMA
        assert!(matches!(
            parse(&format!("{OK}palete: []\n")),
            Err(RulesError::Parse(_))
        ));
        assert_eq!(
            parse(&OK.replace("version: 1", "version: 2")),
            Err(RulesError::UnsupportedVersion(2))
        );
    }
}

#[cfg(test)]
mod viewport_tests {
    use super::*;

    #[test]
    fn viewport_and_layers_default_and_parse() {
        // SUI-SPEC-RULES-VIEWPORT
        let base =
            "version: 1\npalette: []\nspace_steps: []\nforbidden_apis: []\nforbidden_props: []\n";
        let r = parse(base).unwrap();
        assert_eq!((r.viewport.width, r.viewport.height), (360, 640));
        assert!(r.layers.is_empty());
        let r = parse(&format!(
            "{base}layers: [base, toast]\nviewport: {{width: 100, height: 200}}\n"
        ))
        .unwrap();
        assert_eq!(r.layers, vec!["base", "toast"]);
        assert_eq!(r.viewport.height, 200);
    }
}

/// Semantic problems that parse fine but make a rule set useless or contradictory
/// (SUI-SPEC-RULES-LINT). Sorted, so output is deterministic.
pub fn lint(r: &Rules) -> Vec<String> {
    fn dups(name: &str, items: &[String], out: &mut Vec<String>) {
        let mut seen = std::collections::BTreeSet::new();
        for i in items {
            if !seen.insert(i) {
                out.push(format!("{name} contains `{i}` more than once"));
            }
        }
    }
    let mut out = Vec::new();
    if r.palette.is_empty() {
        out.push("palette is empty: every color() call would be an error".into());
    }
    if r.space_steps.is_empty() {
        out.push("space_steps is empty: every space() call would be an error".into());
    }
    dups("palette", &r.palette, &mut out);
    dups("forbidden_apis", &r.forbidden_apis, &mut out);
    dups("forbidden_props", &r.forbidden_props, &mut out);
    dups("layers", &r.layers, &mut out);
    let steps: Vec<String> = r.space_steps.iter().map(u32::to_string).collect();
    dups("space_steps", &steps, &mut out);
    for api in [
        "color", "space", "machine", "stack", "text", "button", "layer",
    ] {
        if r.forbidden_apis.iter().any(|f| f == api) {
            out.push(format!(
                "forbidden_apis lists `{api}`, which is a library constructor"
            ));
        }
    }
    for (name, value) in &r.colors {
        if !r.palette.contains(name) {
            out.push(format!("colors has `{name}` which is not in the palette"));
        }
        let hex = value.strip_prefix('#').unwrap_or("");
        if !matches!(hex.len(), 3 | 6 | 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            out.push(format!(
                "colors.{name} must be a hex colour like #1a73e8, got `{value}`"
            ));
        }
    }
    for (name, url) in &r.assets {
        let ok = url.starts_with("https://") || url.starts_with('/') || url.starts_with("./");
        if !ok {
            out.push(format!(
                "assets.{name} must be an https:// URL or a relative path (/ or ./), got `{url}`"
            ));
        }
    }
    if !r.colors.is_empty() {
        for p in &r.palette {
            if !r.colors.contains_key(p) {
                out.push(format!("palette name `{p}` has no entry in colors"));
            }
        }
    }
    if !(1.0..=21.0).contains(&r.min_contrast) {
        out.push(format!(
            "min_contrast must be between 1 and 21, got {}",
            r.min_contrast
        ));
    }
    if r.viewport.width == 0 || r.viewport.height == 0 {
        out.push("viewport must be non-zero".into());
    }
    if r.viewports.iter().any(|v| v.width == 0 || v.height == 0) {
        out.push("viewports must be non-zero".into());
    }
    out.sort();
    out
}

#[cfg(test)]
mod lint_tests {
    use super::*;

    #[test]
    fn lint_reports_contradictions_sorted() {
        // SUI-SPEC-RULES-LINT
        let r = parse("version: 1\npalette: [a, a]\nspace_steps: []\nforbidden_apis: [color]\nforbidden_props: []\n").unwrap();
        let problems = lint(&r);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems.windows(2).all(|w| w[0] <= w[1]));
        let ok = parse(
            "version: 1\npalette: [a]\nspace_steps: [1]\nforbidden_apis: []\nforbidden_props: []\n",
        )
        .unwrap();
        assert!(lint(&ok).is_empty());
    }

    #[test]
    fn json_schema_lists_exactly_the_rules_fields() {
        // SUI-SPEC-RULES-LINT
        let text = include_str!("../../../schema/rules.schema.json");
        for field in [
            "version",
            "palette",
            "space_steps",
            "forbidden_apis",
            "forbidden_props",
            "layers",
            "viewport",
        ] {
            assert!(text.contains(&format!("\"{field}\"")), "{field}");
        }
        assert!(text.contains("\"additionalProperties\": false"));
    }
}

#[cfg(test)]
mod color_tests {
    use super::*;

    const BASE: &str = "version: 1\npalette: [primary, danger]\nspace_steps: [1]\nforbidden_apis: []\nforbidden_props: []\n";

    #[test]
    fn colors_are_optional_and_linted() {
        // SUI-SPEC-RULES-COLORS
        assert!(lint(&parse(BASE).unwrap()).is_empty());
        let ok = parse(&format!(
            "{BASE}colors: {{primary: '#1a73e8', danger: '#d93025'}}\n"
        ))
        .unwrap();
        assert!(lint(&ok).is_empty());
        let bad = parse(&format!("{BASE}colors: {{primary: red, ghost: '#fff'}}\n")).unwrap();
        let p = lint(&bad);
        assert_eq!(p.len(), 3, "{p:?}");
    }
}

#[cfg(test)]
mod contrast_rule_tests {
    use super::*;

    #[test]
    fn min_contrast_defaults_and_is_linted() {
        // SUI-SPEC-CONTRAST
        let base =
            "version: 1\npalette: [a]\nspace_steps: [1]\nforbidden_apis: []\nforbidden_props: []\n";
        assert_eq!(parse(base).unwrap().min_contrast, 4.5);
        let low = parse(&format!("{base}min_contrast: 0.5\n")).unwrap();
        assert_eq!(lint(&low).len(), 1);
        assert!(lint(&parse(&format!("{base}min_contrast: 3\n")).unwrap()).is_empty());
    }
}

#[cfg(test)]
mod mutation_followups {
    use super::*;

    const BASE: &str = "version: 1
palette: [a]
space_steps: [1]
forbidden_apis: []
forbidden_props: []
";

    #[test]
    fn errors_display_their_cause() {
        // SUI-SPEC-RULES-SCHEMA
        let unsupported = parse(&BASE.replace("version: 1", "version: 3")).unwrap_err();
        assert_eq!(
            unsupported.to_string(),
            "unsupported rules.yaml version 3, expected 1"
        );
        let bad = parse(
            "version: 1
palette: nope
",
        )
        .unwrap_err();
        assert!(bad.to_string().starts_with("invalid rules.yaml: "), "{bad}");
    }

    #[test]
    fn a_zero_viewport_side_is_a_problem_on_its_own() {
        // SUI-SPEC-RULES-LINT
        for v in ["{width: 0, height: 10}", "{width: 10, height: 0}"] {
            let r = parse(&format!(
                "{BASE}viewport: {v}
"
            ))
            .unwrap();
            assert!(lint(&r).iter().any(|p| p.contains("viewport")), "{v}");
        }
        assert!(lint(
            &parse(&format!(
                "{BASE}viewport: {{width: 1, height: 1}}
"
            ))
            .unwrap()
        )
        .is_empty());
    }
}
