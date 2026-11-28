//! rules.yaml schema (spec: docs/spec/rules.yaml-schema, SUI-SPEC-RULES-SCHEMA).
//!
//! Unknown fields are rejected so an AI agent's typos fail loudly instead of
//! silently disabling a rule.

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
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
