//! T2 statechart checks and T3 layout/occlusion checks
//! (SUI-SPEC-M-STATE, SUI-SPEC-M-LAYOUT, SUI-SPEC-M-OCCLUSION).

use crate::locate;
use crate::model::{Kind, Machine, Node};
use safeui_diag::{Diagnostic, Severity};
use safeui_rules::Rules;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

const MARGIN: f64 = 16.0;

/// Display cells: East Asian wide characters and emoji take 2, everything else 1.
/// Must stay identical to `cells` in packages/ui/src/render.ts (SUI-SPEC-M-LAYOUT).
pub fn cells(s: &str) -> f64 {
    s.chars()
        .map(|c| match c as u32 {
            0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1F64F
            | 0x1F900..=0x1F9FF
            | 0x20000..=0x3FFFD => 2.0,
            _ => 1.0,
        })
        .sum()
}

fn size(n: &Node) -> (f64, f64) {
    let chars = cells(&n.label);
    match n.kind {
        Kind::Text => (8.0 * chars, 20.0),
        Kind::Button => (8.0 * chars + 32.0, 40.0),
        Kind::Stack => {
            let flow: Vec<_> = n
                .children
                .iter()
                .filter(|c| c.kind != Kind::Layer)
                .collect();
            let w = flow.iter().map(|c| size(c).0).fold(0.0, f64::max);
            let gaps = n.gap * flow.len().saturating_sub(1) as f64;
            (w, flow.iter().map(|c| size(c).1).sum::<f64>() + gaps)
        }
        Kind::Layer => (n.width, n.height),
    }
}

/// Flow layout of the base view; layers are skipped (they are overlays).
pub fn layout_flow(n: &Node, x: f64, y: f64, out: &mut Vec<(String, Kind, Rect)>) {
    let (w, h) = size(n);
    out.push((n.id.clone(), n.kind.clone(), Rect { x, y, w, h }));
    if n.kind == Kind::Stack {
        let mut cy = y;
        for c in n.children.iter().filter(|c| c.kind != Kind::Layer) {
            layout_flow(c, x, cy, out);
            cy += size(c).1 + n.gap;
        }
    }
}

fn collect_layers<'n>(n: &'n Node, out: &mut Vec<&'n Node>) {
    if n.kind == Kind::Layer {
        out.push(n);
    }
    for c in &n.children {
        collect_layers(c, out);
    }
}

fn place(l: &Node, vw: f64, vh: f64) -> Option<Rect> {
    let (w, h) = (l.width, l.height);
    let (x, y) = match l.place.as_str() {
        "top-start" => (MARGIN, MARGIN),
        "top-end" => (vw - w - MARGIN, MARGIN),
        "bottom-start" => (MARGIN, vh - h - MARGIN),
        "bottom-end" => (vw - w - MARGIN, vh - h - MARGIN),
        "center" => ((vw - w) / 2.0, (vh - h) / 2.0),
        _ => return None,
    };
    Some(Rect { x, y, w, h })
}

fn collect_buttons<'n>(n: &'n Node, out: &mut Vec<&'n Node>) {
    if n.kind == Kind::Button {
        out.push(n);
    }
    for c in &n.children {
        collect_buttons(c, out);
    }
}

fn collect_ids(n: &Node, seen: &mut BTreeSet<String>, dup: &mut BTreeSet<String>) {
    if !seen.insert(n.id.clone()) {
        dup.insert(n.id.clone());
    }
    for c in &n.children {
        collect_ids(c, seen, dup);
    }
}

/// Shortest event path (ties broken by sorted event names) from `initial` to each state.
fn paths(m: &Machine) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if !m.states.contains_key(&m.initial) {
        return out;
    }
    out.insert(m.initial.clone(), vec![format!("initial: {}", m.initial)]);
    let mut queue = VecDeque::from([m.initial.clone()]);
    while let Some(s) = queue.pop_front() {
        for (event, target) in &m.states[&s].on {
            if m.states.contains_key(target) && !out.contains_key(target) {
                let mut p = out[&s].clone();
                p.push(format!("{event} -> {target}"));
                out.insert(target.clone(), p);
                queue.push_back(target.clone());
            }
        }
        if let Some((ms, target)) = &m.states[&s].after {
            if m.states.contains_key(target) && !out.contains_key(target) {
                let mut p = out[&s].clone();
                p.push(format!("after {ms}ms -> {target}"));
                out.insert(target.clone(), p);
                queue.push_back(target.clone());
            }
        }
    }
    out
}

pub fn check_machine(file: &str, source: &str, rules: &Rules, m: &Machine) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut emit = |code: &str,
                    sev: Severity,
                    offset: u32,
                    message: String,
                    help: String,
                    repro: Vec<String>| {
        out.push(Diagnostic {
            code: code.into(),
            severity: sev,
            message,
            location: locate(file, source, offset),
            expected: None,
            found: None,
            help: Some(help),
            repro_path: repro,
        });
    };

    // T2: structure.
    if !m.states.contains_key(&m.initial) {
        emit(
            "SUI0102",
            Severity::Error,
            m.offset,
            format!(
                "initial state `{}` of machine `{}` is not declared",
                m.initial, m.id
            ),
            format!(
                "set `initial` to one of: {}",
                m.states.keys().cloned().collect::<Vec<_>>().join(", ")
            ),
            vec![],
        );
    }
    for (name, s) in &m.states {
        for (event, target) in &s.on {
            if !m.states.contains_key(target) {
                emit(
                    "SUI0102",
                    Severity::Error,
                    s.offset,
                    format!("state `{name}` handles `{event}` -> `{target}`, but `{target}` is not declared"),
                    format!("declare state `{target}` or change the transition target"),
                    vec![],
                );
            }
        }
        if let Some((_, target)) = &s.after {
            if !m.states.contains_key(target) {
                emit(
                    "SUI0102",
                    Severity::Error,
                    s.offset,
                    format!("state `{name}` has an `after` timeout to `{target}`, but `{target}` is not declared"),
                    format!("declare state `{target}` or change the `after.to` target"),
                    vec![],
                );
            }
        }
        // SUI-SPEC-M-EVENTS: every button must send an event this state handles.
        let mut buttons = Vec::new();
        collect_buttons(&s.view, &mut buttons);
        // Buttons a layer intentionally covers (e.g. behind a modal) are inert, so exempt them.
        let mut covered_layers = Vec::new();
        collect_layers(&s.view, &mut covered_layers);
        let covered: BTreeSet<&String> = covered_layers
            .iter()
            .flat_map(|l| l.may_cover.iter())
            .collect();
        for b in buttons {
            if !covered.contains(&b.id) && !s.on.contains_key(&b.on_press) {
                emit(
                    "SUI0107",
                    Severity::Error,
                    b.offset,
                    format!("button `{}` sends `{}`, which state `{name}` does not handle", b.id, b.on_press),
                    format!("add `{}: \"<next state>\"` to `on` of state `{name}` (use the state itself for a no-op), or change onPress", b.on_press),
                    vec![],
                );
            }
        }
        let (mut seen, mut dup) = (BTreeSet::new(), BTreeSet::new());
        collect_ids(&s.view, &mut seen, &mut dup);
        for d in dup {
            emit(
                "SUI0103",
                Severity::Error,
                s.view.offset,
                format!("duplicate node id `{d}` in the view of state `{name}`"),
                "give every node a unique id; ids are used for diagnostics and diffs".into(),
                vec![],
            );
        }
    }
    let reach = paths(m);
    for (name, s) in &m.states {
        if !reach.contains_key(name) && m.states.contains_key(&m.initial) {
            emit(
                "SUI0101",
                Severity::Error,
                s.offset,
                format!("state `{name}` is unreachable from `{}`", m.initial),
                format!("add a transition into `{name}` or remove the state"),
                vec![],
            );
        }
    }

    // T3: layout per reachable state.
    let (vw, vh) = (
        f64::from(rules.viewport.width),
        f64::from(rules.viewport.height),
    );
    for (name, s) in &m.states {
        let Some(repro) = reach.get(name) else {
            continue;
        };
        let mut flow = Vec::new();
        layout_flow(&s.view, 0.0, 0.0, &mut flow);
        let mut layers = Vec::new();
        collect_layers(&s.view, &mut layers);
        for l in layers {
            if !rules.layers.is_empty() && !rules.layers.contains(&l.layer) {
                emit(
                    "SUI0104",
                    Severity::Error,
                    l.offset,
                    format!("layer `{}` is not in rules.layers", l.layer),
                    format!("use one of: {}", rules.layers.join(", ")),
                    repro.clone(),
                );
            }
            let Some(rect) = place(l, vw, vh) else {
                emit(
                    "SUI0105",
                    Severity::NeedsReview,
                    l.offset,
                    format!("unknown place `{}` for layer `{}`", l.place, l.id),
                    "use one of: top-start, top-end, bottom-start, bottom-end, center".into(),
                    repro.clone(),
                );
                continue;
            };
            if rect.x < 0.0 || rect.y < 0.0 || rect.x + rect.w > vw || rect.y + rect.h > vh {
                emit(
                    "SUI0106",
                    Severity::Error,
                    l.offset,
                    format!(
                        "layer `{}` does not fit in the {vw}x{vh} viewport in state `{name}`",
                        l.id
                    ),
                    "reduce its width/height or choose another place".into(),
                    repro.clone(),
                );
            }
            for (id, kind, r) in &flow {
                if *kind == Kind::Button && rect.overlaps(r) && !l.may_cover.contains(id) {
                    emit(
                        "SUI0100",
                        Severity::Error,
                        l.offset,
                        format!("layer `{}` covers button `{id}` in state `{name}`", l.id),
                        format!("move or shrink the layer, or add \"{id}\" to its mayCover if covering is intended"),
                        repro.clone(),
                    );
                }
            }
        }
    }
    out
}

/// Predicted rectangles for every node of one state (SUI-SPEC-ORACLE).
#[derive(Debug, Clone, PartialEq)]
pub struct StateLayout {
    pub machine: String,
    pub state: String,
    pub nodes: Vec<(String, Rect)>,
    /// child id -> parent id (the containing stack or layer).
    pub parents: BTreeMap<String, String>,
}

fn collect_parents(n: &Node, out: &mut BTreeMap<String, String>) {
    for c in &n.children {
        out.insert(c.id.clone(), n.id.clone());
        collect_parents(c, out);
    }
}

/// Flow nodes plus placed layers, per state, in sorted state order.
pub fn layouts(m: &Machine, rules: &Rules) -> Vec<StateLayout> {
    let (vw, vh) = (
        f64::from(rules.viewport.width),
        f64::from(rules.viewport.height),
    );
    m.states
        .iter()
        .map(|(name, s)| {
            let mut flow = Vec::new();
            layout_flow(&s.view, 0.0, 0.0, &mut flow);
            let mut nodes: Vec<(String, Rect)> =
                flow.into_iter().map(|(id, _, r)| (id, r)).collect();
            let mut layers = Vec::new();
            collect_layers(&s.view, &mut layers);
            for l in layers {
                if let Some(r) = place(l, vw, vh) {
                    nodes.push((l.id.clone(), r));
                }
            }
            let mut parents = BTreeMap::new();
            collect_parents(&s.view, &mut parents);
            StateLayout {
                machine: m.id.clone(),
                state: name.clone(),
                nodes,
                parents,
            }
        })
        .collect()
}
