//! Screen-level mutation testing (SUI-SPEC-M-MUTATE): break a shipped screen on purpose and require that
//! the checker notices. A surviving mutant is a kind of breakage the gates cannot see.

use safeui_check::check_source;

fn rules() -> safeui_rules::Rules {
    safeui_rules::parse(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/rules.yaml"
        ))
        .unwrap(),
    )
    .unwrap()
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../").to_owned() + rel)
        .unwrap()
        .replace("\r\n", "\n")
}

fn signature(file: &str, src: &str, r: &safeui_rules::Rules) -> Vec<String> {
    let mut v: Vec<String> = check_source(file, src, r)
        .iter()
        .map(|d| format!("{}@{}", d.code, d.message))
        .collect();
    v.sort();
    v
}

/// (description, mutated source)
fn mutants(src: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = src.split('\n').collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim();
        if t.is_empty() || t.starts_with("//") || t == "}" || t == "]" || t == "})" || t == "});" {
            continue;
        }
        // delete the line
        let mut v = lines.clone();
        v.remove(i);
        out.push((
            format!(
                "delete line {}: {}",
                i + 1,
                t.chars().take(50).collect::<String>()
            ),
            v.join("\n"),
        ));
        // nudge every number on the line by one (cols, max, min, ms, width...)
        for (pos, ch) in l.char_indices() {
            if ch.is_ascii_digit()
                && !l[..pos].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '.')
            {
                let end = l[pos..]
                    .find(|c: char| !c.is_ascii_digit())
                    .map_or(l.len(), |e| pos + e);
                if let Ok(n) = l[pos..end].parse::<i64>() {
                    for d in [-1i64, 1] {
                        if n + d < 0 {
                            continue;
                        }
                        let mut v = lines.clone();
                        let nl = format!("{}{}{}", &l[..pos], n + d, &l[end..]);
                        v[i] = &nl;
                        out.push((format!("line {}: {} -> {}", i + 1, n, n + d), v.join("\n")));
                    }
                }
            }
        }
    }
    out
}

#[test]
fn screen_mutants_are_mostly_detected() {
    // SUI-SPEC-M-MUTATE
    let r = rules();
    let files = [
        "examples/screens/todo-resource.ts",
        "examples/screens/paged-table.ts",
        "examples/apps2/booking-form.ts",
        "examples/screens/routed-shop.ts",
        "examples/screens/profile-card.ts",
    ];
    let (mut total, mut killed) = (0usize, 0usize);
    let mut survivors = Vec::new();
    for f in files {
        let src = read(f);
        let base = signature(f, &src, &r);
        assert!(base.is_empty(), "{f} must start clean: {base:?}");
        for (what, m) in mutants(&src) {
            total += 1;
            if signature(f, &m, &r) != base {
                killed += 1;
            } else {
                survivors.push(format!("{f}: {what}"));
            }
        }
    }
    let score = killed as f64 / total as f64;
    eprintln!("mutants: {total}, killed: {killed}, score {score:.2}");
    for s in &survivors {
        eprintln!("  survived: {s}");
    }
    assert!(total > 200, "{total} mutants");
    assert!(score >= 0.55, "mutation score {score:.2} is below 0.55");
}

#[test]
fn a_large_app_is_checked_within_the_time_budget() {
    // SUI-SPEC-M-MUTATE: checking cost stays practical (generous bound; the point is "seconds, not minutes")
    let r = rules();
    let mut states = String::new();
    for i in 0..10 {
        states.push_str(&format!(
            "s{i}: {{ view: stack({{ id: \"root\", padding: space(2), gap: space(1), children: [ list({{ id: \"l\", resource: \"data\", count: \"n\", max: 100, gap: space(1), item: (i) => text({{ id: `r${{i}}`, content: \"row\", cols: 6 }}), empty: text({{ id: \"e\", content: \"none\", cols: 6 }}) }}), text({{ id: \"ld\", content: \"...\", cols: 4, when: {{ key: \"data\", is: \"equals\", value: \"loading\" }} }}), text({{ id: \"er\", content: \"err\", cols: 4, when: {{ key: \"data\", is: \"equals\", value: \"error\" }} }}), text({{ id: \"to\", content: \"slow\", cols: 4, when: {{ key: \"data\", is: \"equals\", value: \"timeout\" }} }}), button({{ id: \"re\", label: \"Retry\", onPress: \"load\", when: {{ key: \"data\", is: \"atLeast\", n: 0 }} }}) ] }}), on: {{ load: \"s{}\" }} }},\n",
            (i + 1) % 10
        ));
    }
    let src = format!(
        "machine({{ id: \"big\", initial: \"s0\", context: {{ n: int({{ value: 0, min: 0, max: 100 }}) }}, resources: {{ data: resource({{ load: \"load\" }}) }}, states: {{\n{states}}} }});"
    );
    let start = std::time::Instant::now();
    let d = check_source("big.ts", &src, &r);
    let took = start.elapsed();
    eprintln!("large app: {} findings in {took:?}", d.len());
    assert!(
        took < std::time::Duration::from_secs(60),
        "checking took {took:?}"
    );
}
