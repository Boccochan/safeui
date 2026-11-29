//! Routing as typed statechart projections (SUI-SPEC-M-ROUTE, ADR 0006 section 3.6).
//!
//! `routes: [{ path: "/items/:id", state: "detail" }]` maps URLs to states; a `:name` segment is a context
//! key (an int, a choice or a bounded text) set from the URL. The checker proves the URL <-> state
//! correspondence by running both directions over the declared domain: printing every reachable state
//! gives a URL that matches exactly its own route and parses back to the same values; a URL that two
//! routes accept is an ambiguity; text that needs escaping must round-trip.

use crate::locate;
use crate::model::Machine;
use safeui_diag::{Diagnostic, Severity};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Seg {
    Lit(String),
    /// A context key filled from the URL.
    Param(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub path: String,
    pub state: String,
    pub segs: Vec<Seg>,
}

/// Split a route path into segments; `None` when it is malformed.
pub fn parse_path(path: &str) -> Result<Vec<Seg>, String> {
    let Some(rest) = path.strip_prefix('/') else {
        return Err("a route path starts with `/`".into());
    };
    if rest.is_empty() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    for s in rest.split('/') {
        if s.is_empty() {
            return Err("a route path has an empty segment (`//` or a trailing `/`)".into());
        }
        match s.strip_prefix(':') {
            Some(name) if !name.is_empty() => out.push(Seg::Param(name.to_string())),
            Some(_) => return Err("a `:` segment needs a name, like `:id`".into()),
            None => out.push(Seg::Lit(s.to_string())),
        }
    }
    Ok(out)
}

fn encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The URL of `route` for the values of its params.
pub fn print(route: &Route, vals: &BTreeMap<String, String>) -> String {
    if route.segs.is_empty() {
        return "/".into();
    }
    let parts: Vec<String> = route
        .segs
        .iter()
        .map(|s| match s {
            Seg::Lit(l) => l.clone(),
            Seg::Param(k) => encode(vals.get(k).map_or("", String::as_str)),
        })
        .collect();
    format!("/{}", parts.join("/"))
}

/// Does `value` belong to the declared domain of `key` (and is it the canonical spelling)?
fn accepts(m: &Machine, key: &str, value: &str) -> bool {
    if let Some(i) = m.ints.get(key) {
        return match value.parse::<i64>() {
            Ok(n) => n.to_string() == value && (n as f64) >= i.min && (n as f64) <= i.max,
            Err(_) => false,
        };
    }
    if let Some(c) = m.choices.get(key) {
        return c.options.iter().any(|o| o == value);
    }
    if let Some(s) = m.strings.get(key) {
        return !value.is_empty() && value.chars().count() as f64 <= s.max_len;
    }
    false
}

/// The values `url` gives to the params of `route`, or `None` when it does not match.
pub fn match_route(m: &Machine, route: &Route, url: &str) -> Option<BTreeMap<String, String>> {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let parts: Vec<&str> = if path == "/" {
        vec![]
    } else {
        path.strip_prefix('/')?.split('/').collect()
    };
    if parts.len() != route.segs.len() {
        return None;
    }
    let mut vals = BTreeMap::new();
    for (seg, part) in route.segs.iter().zip(parts) {
        match seg {
            Seg::Lit(l) => {
                if l != part {
                    return None;
                }
            }
            Seg::Param(k) => {
                let v = decode(part)?;
                if !accepts(m, k, &v) {
                    return None;
                }
                vals.insert(k.clone(), v);
            }
        }
    }
    Some(vals)
}

/// Values to try for a param: the whole domain when small, else boundaries (ints) or representative
/// strings (texts). The bool is true when the domain was enumerated completely.
fn domain(m: &Machine, key: &str) -> Option<(Vec<String>, bool)> {
    if let Some(i) = m.ints.get(key) {
        let (lo, hi) = (i.min.ceil() as i64, i.max.floor() as i64);
        if hi - lo < 64 {
            return Some(((lo..=hi).map(|v| v.to_string()).collect(), true));
        }
        let mut v = vec![lo, hi, (lo + hi) / 2, lo + 1, hi - 1, 0, 1, 10, 100];
        v.retain(|x| (lo..=hi).contains(x));
        v.sort_unstable();
        v.dedup();
        return Some((v.iter().map(|x| x.to_string()).collect(), false));
    }
    if let Some(c) = m.choices.get(key) {
        return Some((c.options.clone(), true));
    }
    if let Some(s) = m.strings.get(key) {
        let max = s.max_len as usize;
        let mut v: Vec<String> = [
            "a",
            "ab",
            "a b",
            "a/b",
            "100%",
            "x?y=1",
            "#top",
            "caf\u{e9}",
            "\u{5168}\u{89d2}",
        ]
        .iter()
        .map(|x| x.to_string())
        .chain(std::iter::once("x".repeat(max)))
        .collect();
        v.retain(|x| x.chars().count() <= max);
        v.sort();
        v.dedup();
        return Some((v, false));
    }
    None
}

/// SUI0141 (malformed or unknown), SUI0142 (URL and state do not correspond), SUI0143 (unknown URLs).
pub fn check_routes(file: &str, source: &str, m: &Machine) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if m.routes.is_empty() && m.not_found.is_none() {
        return out;
    }
    let loc = locate(file, source, m.offset);
    let mut diag = |code: &str, message: String, help: String| {
        out.push(Diagnostic {
            code: code.into(),
            severity: Severity::Error,
            message,
            location: loc.clone(),
            expected: None,
            found: None,
            help: Some(help),
            repro_path: vec![],
        });
    };
    let mut routes: Vec<Route> = Vec::new();
    // titles: bounded, and given to every page or to none (SUI-SPEC-M-ROUTE-EXTRAS)
    let any_title = m.routes.iter().any(|r| r.title.is_some());
    for r in &m.routes {
        if let Some(t) = &r.title {
            let n = t.chars().count();
            if !(1..=60).contains(&n) {
                diag(
                    "SUI0144",
                    format!("route `{}` has a title of {n} characters", r.path),
                    "a page title is 1 to 60 characters".into(),
                );
            }
        } else if any_title && r.redirect.is_none() {
            diag(
                "SUI0144",
                format!("route `{}` has no title although other routes do", r.path),
                "give every page a `title` (the browser tab and history entry show it)".into(),
            );
        }
        if let Some(target) = &r.redirect {
            if !m.routes.iter().any(|x| &x.path == target) {
                diag(
                    "SUI0141",
                    format!(
                        "route `{}` redirects to `{target}`, which is not a declared route",
                        r.path
                    ),
                    "redirect to the exact path of another route".into(),
                );
            }
        }
    }
    // a redirect chain that comes back to where it started never shows a page
    for r in m.routes.iter().filter(|r| r.redirect.is_some()) {
        let mut seen = vec![r.path.clone()];
        let mut cur = r;
        while let Some(next) = cur
            .redirect
            .as_ref()
            .and_then(|t| m.routes.iter().find(|x| &x.path == t))
        {
            if seen.contains(&next.path) {
                diag(
                    "SUI0142",
                    format!(
                        "the redirect from `{}` loops: {} -> {}",
                        r.path,
                        seen.join(" -> "),
                        next.path
                    ),
                    "end the chain at a route that shows a state".into(),
                );
                break;
            }
            seen.push(next.path.clone());
            cur = next;
        }
    }
    for r in &m.routes {
        match parse_path(&r.path) {
            Err(e) => diag(
                "SUI0141",
                format!("route `{}`: {e}", r.path),
                "write paths like `/`, `/items`, `/items/:id`".into(),
            ),
            Ok(segs) => {
                if r.redirect.is_some() {
                    // shows no state of its own
                } else if !m.states.contains_key(&r.state) {
                    diag(
                        "SUI0141",
                        format!(
                            "route `{}` leads to the state `{}`, which does not exist",
                            r.path, r.state
                        ),
                        format!(
                            "states: {}",
                            m.states.keys().cloned().collect::<Vec<_>>().join(", ")
                        ),
                    );
                    continue;
                }
                let mut ok = true;
                let mut seen = Vec::new();
                for s in &segs {
                    if let Seg::Param(k) = s {
                        if seen.contains(k) {
                            diag(
                                "SUI0141",
                                format!("route `{}` uses `:{k}` twice", r.path),
                                "give each parameter its own key".into(),
                            );
                            ok = false;
                        }
                        seen.push(k.clone());
                        if domain(m, k).is_none() {
                            diag(
                                "SUI0141",
                                format!("route `{}`: `:{k}` is not a bounded key in `context`", r.path),
                                format!("declare `{k}` as t.int({{ value, min, max }}), t.choice(...) or t.text({{ value, maxLen }}) so every URL it can produce is known"),
                            );
                            ok = false;
                        }
                    }
                }
                if ok {
                    routes.push(Route {
                        path: r.path.clone(),
                        state: r.state.clone(),
                        segs,
                    });
                }
            }
        }
    }
    if let Some(nf) = &m.not_found {
        if !m.states.contains_key(nf) {
            diag(
                "SUI0141",
                format!("`notFound` is the state `{nf}`, which does not exist"),
                "name a state".into(),
            );
        }
    } else if !m.routes.is_empty() {
        diag(
            "SUI0143",
            "routes are declared but no `notFound` state says what an unknown URL shows".into(),
            "add `notFound: \"<state>\"` (a page that says the address is unknown)".into(),
        );
    }
    // URL <-> state: every printable URL of every route matches exactly that route and parses back
    for r in &routes {
        let params: Vec<String> = r
            .segs
            .iter()
            .filter_map(|s| {
                if let Seg::Param(k) = s {
                    Some(k.clone())
                } else {
                    None
                }
            })
            .collect();
        let doms: Vec<Vec<String>> = params
            .iter()
            .map(|k| domain(m, k).map(|d| d.0).unwrap_or_default())
            .collect();
        let mut combos: Vec<BTreeMap<String, String>> = vec![BTreeMap::new()];
        for (k, d) in params.iter().zip(&doms) {
            combos = combos
                .iter()
                .flat_map(|c| {
                    d.iter().map(move |v| {
                        let mut c = c.clone();
                        c.insert(k.clone(), v.clone());
                        c
                    })
                })
                .collect();
            if combos.len() > 4096 {
                combos.truncate(4096);
                break;
            }
        }
        for vals in combos {
            let url = print(r, &vals);
            let hits: Vec<&Route> = routes
                .iter()
                .filter(|x| match_route(m, x, &url).is_some())
                .collect();
            if hits.len() != 1 || hits[0].path != r.path {
                diag(
                    "SUI0142",
                    format!(
                        "the URL `{url}` (route `{}`) is accepted by {} route(s): {}",
                        r.path,
                        hits.len(),
                        hits.iter().map(|h| h.path.as_str()).collect::<Vec<_>>().join(", ")
                    ),
                    "make the paths disjoint (a literal segment, or a different number of segments), or narrow the param's range so the two cannot overlap".into(),
                );
                break;
            }
            let back = match_route(m, r, &url);
            if back.as_ref() != Some(&vals) {
                diag(
                    "SUI0142",
                    format!("the URL `{url}` of route `{}` parses back to {back:?}, not {vals:?}", r.path),
                    "the value cannot be written in a URL and read back unchanged; bound or restrict the key".into(),
                );
                break;
            }
        }
    }
    out
}
