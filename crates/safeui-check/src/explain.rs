//! Long-form explanations per diagnostic code (SUI-SPEC-CLI-EXPLAIN).

pub struct Explanation {
    pub code: &'static str,
    pub title: &'static str,
    pub why: &'static str,
    pub bad: &'static str,
    pub good: &'static str,
}

pub const ALL: &[Explanation] = &[
    Explanation {
        code: "SUI0000",
        title: "syntax error",
        why: "The file does not parse, so no other check could run.",
        bad: "color('primary';",
        good: "color('primary');",
    },
    Explanation {
        code: "SUI0001",
        title: "color not in palette",
        why: "Colors come only from the palette in rules.yaml so the UI stays consistent.",
        bad: "color('hotpink')",
        good: "color('primary')",
    },
    Explanation {
        code: "SUI0002",
        title: "space step not in scale",
        why: "Spacing uses a fixed scale (space_steps in rules.yaml); off-scale values cause visual drift.",
        bad: "space(5)",
        good: "space(4)",
    },
    Explanation {
        code: "SUI0003",
        title: "forbidden API",
        why: "Effects, timers and DOM globals make behaviour unpredictable and cannot be checked statically.",
        bad: "useEffect(() => {}, [])",
        good: "declare a statechart transition and a declared command instead",
    },
    Explanation {
        code: "SUI0004",
        title: "forbidden property",
        why: "Raw style/className bypass tokens; the checker cannot verify them.",
        bad: "{ style: 'color: red' }",
        good: "{ color: color('danger') }",
    },
];

pub fn explain(code: &str) -> Option<&'static Explanation> {
    ALL.iter().find(|e| e.code == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emitted_code_has_an_explanation() {
        // SUI-SPEC-CLI-EXPLAIN
        for c in ["SUI0000", "SUI0001", "SUI0002", "SUI0003", "SUI0004"] {
            assert!(explain(c).is_some(), "{c}");
        }
        assert!(explain("SUI9999").is_none());
    }
}
