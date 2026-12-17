//! T2 statechart checks and T3 layout/occlusion checks
//! (SUI-SPEC-M-STATE, SUI-SPEC-M-LAYOUT, SUI-SPEC-M-OCCLUSION, SUI-SPEC-M-EVENTS, SUI-SPEC-M-AFTER).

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
const TEXT_H: f64 = 20.0;
const BUTTON_H: f64 = 40.0;
/// Icons are a square of this many px (SUI-SPEC-M-IMAGE).
const ICON_SIZE: f64 = 24.0;
/// Glyph names an `icon` may use.
pub const ICONS: [&str; 13] = [
    "search",
    "close",
    "check",
    "menu",
    "star",
    "user",
    "mail",
    "home",
    "settings",
    "plus",
    "minus",
    "arrow-left",
    "arrow-right",
];
/// Compact button: 8px per cell + 16px wide, 32px high.
const COMPACT_H: f64 = 32.0;
/// Toggle: a 20px square, an 8px gap, then the label (SUI-SPEC-M-TOGGLE).
const TOGGLE_BOX: f64 = 20.0;
const TOGGLE_GAP: f64 = 8.0;
/// Progress bar: 8px per column (default 20), 12px high (SUI-SPEC-M-PROGRESS).
const DEFAULT_PROGRESS_COLS: f64 = 20.0;
const PROGRESS_H: f64 = 12.0;
const INPUT_H: f64 = 40.0;
const DEFAULT_INPUT_COLS: f64 = 20.0;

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

/// Typography variants (SUI-SPEC-M-TYPO): (name, px per display cell, line height).
/// Cell = ceil(0.6 * font size) for the monospace face; must match packages/ui/src/render.ts.
pub const VARIANTS: &[(&str, f64, f64)] = &[
    ("body", 8.0, 20.0),
    ("heading", 11.0, 28.0),
    ("caption", 7.0, 16.0),
];

pub fn variant_metrics(name: &str) -> Option<(f64, f64)> {
    VARIANTS.iter().find(|v| v.0 == name).map(|v| (v.1, v.2))
}

/// Greedy word wrap into a box `cols` cells wide. `Err` when a word is wider than the box.
pub fn wrap_lines(s: &str, cols: f64) -> Result<usize, String> {
    if has_wide(s) {
        return wrap_lines_chars(s, cols);
    }
    let (mut lines, mut cur) = (1usize, 0.0f64);
    let mut any = false;
    for word in s.split_whitespace() {
        any = true;
        let w = cells(word);
        if w > cols {
            return Err(format!(
                "word `{word}` needs {w} columns but the box is {cols}"
            ));
        }
        if cur == 0.0 {
            cur = w;
        } else if cur + 1.0 + w <= cols {
            cur += 1.0 + w;
        } else {
            lines += 1;
            cur = w;
        }
    }
    Ok(if any { lines } else { 1 })
}

fn has_wide(s: &str) -> bool {
    s.chars().any(|c| cells(&c.to_string()) > 1.0)
}

/// Text with wide (East Asian) characters wraps between any two characters (SUI-SPEC-M-WRAP);
/// whitespace runs collapse to one space and a space that does not fit hangs at the line end.
fn wrap_lines_chars(s: &str, cols: f64) -> Result<usize, String> {
    let (mut lines, mut cur) = (1usize, 0.0f64);
    let norm = s.split_whitespace().collect::<Vec<_>>().join(" ");
    for ch in norm.chars() {
        let w = cells(&ch.to_string());
        if w > cols {
            return Err(format!(
                "character `{ch}` needs {w} columns but the box is {cols}"
            ));
        }
        if ch == ' ' {
            if cur + w <= cols {
                cur += w;
            }
        } else if cur + w > cols {
            lines += 1;
            cur = w;
        } else {
            cur += w;
        }
    }
    Ok(lines)
}

fn text_size(n: &Node) -> (f64, f64) {
    let (cell, line) = variant_metrics(&n.variant).unwrap_or((8.0, TEXT_H));
    match (n.wrap, n.cols) {
        (true, Some(cols)) => {
            let lines = wrap_lines(&n.label, cols).unwrap_or(1);
            (cell * cols, line * lines as f64)
        }
        _ => (cell * n.cols.unwrap_or_else(|| cells(&n.label)), line),
    }
}
/// Children that take part in flow layout (layers are overlays).
fn flow_children(n: &Node) -> impl Iterator<Item = &Node> {
    n.children.iter().filter(|c| c.kind != Kind::Layer)
}

/// Offset of a child of size `inner` inside `outer` for start/center/end alignment.
fn align_offset(align: &str, outer: f64, inner: f64) -> f64 {
    match align {
        "center" => (outer - inner) / 2.0,
        "end" => outer - inner,
        _ => 0.0,
    }
}

fn flow_size(n: &Node, row: bool) -> (f64, f64) {
    let kids: Vec<(f64, f64)> = flow_children(n).map(size).collect();
    let gaps = n.gap * kids.len().saturating_sub(1) as f64;
    if row {
        (
            kids.iter().map(|k| k.0).sum::<f64>() + gaps,
            kids.iter().map(|k| k.1).fold(0.0, f64::max),
        )
    } else {
        (
            kids.iter().map(|k| k.0).fold(0.0, f64::max),
            kids.iter().map(|k| k.1).sum::<f64>() + gaps,
        )
    }
}

/// Content size a layer needs (children as a column plus padding on both sides).
fn layer_content(n: &Node) -> (f64, f64) {
    let (w, h) = flow_size(n, false);
    (w + 2.0 * n.padding, h + 2.0 * n.padding)
}

fn size(n: &Node) -> (f64, f64) {
    match n.kind {
        Kind::Text => text_size(n),
        // a button with `cols` has a fixed text box (needed when its label follows a value)
        Kind::Button if n.compact => (
            8.0 * n.cols.unwrap_or_else(|| cells(&n.label)) + 16.0,
            COMPACT_H,
        ),
        Kind::Button => (
            8.0 * n.cols.unwrap_or_else(|| cells(&n.label)) + 32.0,
            BUTTON_H,
        ),
        Kind::Input => (8.0 * n.cols.unwrap_or(DEFAULT_INPUT_COLS) + 16.0, INPUT_H),
        Kind::Toggle => (TOGGLE_BOX + TOGGLE_GAP + 8.0 * cells(&n.label), BUTTON_H),
        Kind::Image | Kind::Island | Kind::Canvas => {
            (n.width.unwrap_or(0.0), n.height.unwrap_or(0.0))
        }
        // a shape is sized by its own `w` and `h` at their initial values
        Kind::Shape => n.shape_rect.map_or((0.0, 0.0), |r| (r.2, r.3)),
        Kind::Icon => (ICON_SIZE, ICON_SIZE),
        Kind::Progress => (8.0 * n.cols.unwrap_or(DEFAULT_PROGRESS_COLS), PROGRESS_H),
        Kind::Select => (
            n.options.iter().map(|o| 8.0 * cells(o) + 32.0).sum(),
            BUTTON_H,
        ),
        Kind::Stack | Kind::Row => {
            let (w, h) = flow_size(n, n.kind == Kind::Row);
            // a `fillHeight` root gets the viewport height through `height` (see layout_flow)
            (w + 2.0 * n.padding, n.height.unwrap_or(h + 2.0 * n.padding))
        }
        Kind::Layer => {
            let (cw, ch) = layer_content(n);
            (n.width.unwrap_or(cw), n.height.unwrap_or(ch))
        }
    }
}

/// Flow layout; layers are skipped (they are overlays) and handled by `layout_layer_children`.
/// A `fill` root is as wide as the viewport `vw` (SUI-SPEC-M-FILL).
pub fn layout_flow(
    n: &Node,
    x: f64,
    y: f64,
    (vw, vh): (f64, f64),
    out: &mut Vec<(String, Kind, Rect)>,
) {
    if n.fill_height {
        let mut root = n.clone();
        root.height = Some(vh);
        layout_node(&root, x, y, n.fill.then_some(vw), out);
    } else {
        layout_node(n, x, y, n.fill.then_some(vw), out);
    }
}

/// Widths a row gives its children: fill children share what is left after the others and the gaps.
fn row_widths(n: &Node, inner_w: f64) -> Vec<f64> {
    let kids: Vec<&Node> = flow_children(n).collect();
    let fixed: f64 = kids.iter().filter(|c| !c.fill).map(|c| size(c).0).sum();
    let fills = kids.iter().filter(|c| c.fill).count() as f64;
    let gaps = n.gap * kids.len().saturating_sub(1) as f64;
    let share = if fills > 0.0 {
        ((inner_w - fixed - gaps) / fills).max(0.0)
    } else {
        0.0
    };
    kids.iter()
        .map(|c| if c.fill { share } else { size(c).0 })
        .collect()
}

fn layout_node(n: &Node, x: f64, y: f64, fw: Option<f64>, out: &mut Vec<(String, Kind, Rect)>) {
    let (nw, h) = size(n);
    let w = fw.unwrap_or(nw);
    out.push((n.id.clone(), n.kind.clone(), Rect { x, y, w, h }));
    match n.kind {
        Kind::Stack => {
            let inner_w = w - 2.0 * n.padding;
            let inner_h = h - 2.0 * n.padding;
            if n.scroll {
                // a fixed viewport: the content is laid out in full, then clipped to the box, so what is
                // checked later is what can be seen (a child scrolled out of view covers nothing)
                let mut inner: Vec<(String, Kind, Rect)> = Vec::new();
                let mut cy = y + n.padding;
                for c in flow_children(n) {
                    let cw = if c.fill { inner_w } else { size(c).0 };
                    layout_node(
                        c,
                        x + n.padding + align_offset(&n.align, inner_w, cw),
                        cy,
                        c.fill.then_some(cw),
                        &mut inner,
                    );
                    cy += size(c).1 + n.gap;
                }
                let (bx0, by0) = (x + n.padding, y + n.padding);
                let (bx1, by1) = (x + n.padding + inner_w, y + n.padding + inner_h);
                for (id, k, r) in inner {
                    let (x0, y0) = (r.x.max(bx0), r.y.max(by0));
                    let (x1, y1) = ((r.x + r.w).min(bx1), (r.y + r.h).min(by1));
                    let clipped = if x1 > x0 && y1 > y0 {
                        Rect {
                            x: x0,
                            y: y0,
                            w: x1 - x0,
                            h: y1 - y0,
                        }
                    } else {
                        Rect {
                            x: x0.min(bx1),
                            y: y0.min(by1),
                            w: 0.0,
                            h: 0.0,
                        }
                    };
                    out.push((id, k, clipped));
                }
                return;
            }
            let kids: Vec<&Node> = flow_children(n).collect();
            let used: f64 = kids.iter().map(|c| size(c).1).sum::<f64>()
                + n.gap * kids.len().saturating_sub(1) as f64;
            let free = (inner_h - used).max(0.0);
            // vertical distribution only has room to move in a stack with a definite height
            let (mut cy, extra) = match n.justify.as_str() {
                "end" => (y + n.padding + free, 0.0),
                "center" => (y + n.padding + free / 2.0, 0.0),
                "between" if kids.len() > 1 => (y + n.padding, free / (kids.len() - 1) as f64),
                _ => (y + n.padding, 0.0),
            };
            for c in kids {
                let cw = if c.fill { inner_w } else { size(c).0 };
                layout_node(
                    c,
                    x + n.padding + align_offset(&n.align, inner_w, cw),
                    cy,
                    c.fill.then_some(cw),
                    out,
                );
                cy += size(c).1 + n.gap + extra;
            }
        }
        Kind::Row => {
            let inner_w = w - 2.0 * n.padding;
            let inner_h = h - 2.0 * n.padding;
            let widths = row_widths(n, inner_w);
            let count = widths.len();
            let free =
                (inner_w - widths.iter().sum::<f64>() - n.gap * count.saturating_sub(1) as f64)
                    .max(0.0);
            let (mut cx, extra) = match n.justify.as_str() {
                "end" => (x + n.padding + free, 0.0),
                "center" => (x + n.padding + free / 2.0, 0.0),
                "between" if count > 1 => (x + n.padding, free / (count - 1) as f64),
                _ => (x + n.padding, 0.0),
            };
            for (c, cw) in flow_children(n).zip(widths) {
                let ch = size(c).1;
                layout_node(
                    c,
                    cx,
                    y + n.padding + align_offset(&n.align, inner_h, ch),
                    c.fill.then_some(cw),
                    out,
                );
                cx += cw + n.gap + extra;
            }
        }
        Kind::Canvas => {
            // shapes sit at explicit positions inside the box; what leaves the box is clipped away
            // the window shows the content at the initial zoom and pan; positions are laid out in window pixels
            let (zoom, panx, pany) = n
                .canvas_view
                .as_ref()
                .map_or((1.0, 0.0, 0.0), |c| (c.zoom0 / 100.0, c.pan0.0, c.pan0.1));
            place_shapes(
                &n.children,
                (x, y),
                (x, y, x + w, y + h),
                (zoom, panx, pany),
                out,
            );
        }
        _ => {}
    }
}

/// Place shapes at `origin + (x, y)`, clipped to `clip` (x0, y0, x1, y1); a group places its children relative to itself
/// and clips them to its own visible part.
fn place_shapes(
    children: &[Node],
    origin: (f64, f64),
    clip: (f64, f64, f64, f64),
    (zoom, panx, pany): (f64, f64, f64),
    out: &mut Vec<(String, Kind, Rect)>,
) {
    for c in children.iter().filter(|c| c.kind == Kind::Shape) {
        let (sx, sy, sw, sh) = c.shape_rect.unwrap_or((0.0, 0.0, 0.0, 0.0));
        let (sx, sy, sw, sh) = ((sx - panx) * zoom, (sy - pany) * zoom, sw * zoom, sh * zoom);
        let (ax, ay) = (origin.0 + sx, origin.1 + sy);
        let (x0, y0) = (ax.max(clip.0), ay.max(clip.1));
        let (x1, y1) = ((ax + sw).min(clip.2), (ay + sh).min(clip.3));
        let r = if x1 > x0 && y1 > y0 {
            Rect {
                x: x0,
                y: y0,
                w: x1 - x0,
                h: y1 - y0,
            }
        } else {
            Rect {
                x: x0.min(clip.2),
                y: y0.min(clip.3),
                w: 0.0,
                h: 0.0,
            }
        };
        out.push((c.id.clone(), c.kind.clone(), r));
        if !c.children.is_empty() {
            let inner = (r.x, r.y, r.x + r.w, r.y + r.h);
            place_shapes(&c.children, (ax, ay), inner, (zoom, 0.0, 0.0), out);
        }
    }
}

/// Lay out a placed layer's children inside its padding box as a column.
fn layout_layer_children(l: &Node, rect: &Rect, out: &mut Vec<(String, Kind, Rect)>) {
    let mut cy = rect.y + l.padding;
    let inner_w = rect.w - 2.0 * l.padding;
    for c in flow_children(l) {
        layout_node(c, rect.x + l.padding, cy, c.fill.then_some(inner_w), out);
        cy += size(c).1 + l.gap;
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

/// Layers drawn after the layer `id` (tree order is draw order).
fn layers_after<'n>(root: &'n Node, id: &str) -> Vec<&'n Node> {
    let mut all = Vec::new();
    collect_layers(root, &mut all);
    let at = all
        .iter()
        .position(|l| l.id == id)
        .map_or(all.len(), |i| i + 1);
    all.split_off(at)
}

/// Gap between an anchored layer and its anchor.
const ANCHOR_GAP: f64 = 4.0;

fn place(l: &Node, vw: f64, vh: f64, flow: &[(String, Kind, Rect)]) -> Option<Rect> {
    let (w, h) = size(l);
    if let Some(a) = &l.anchor {
        let ar = flow.iter().find(|(id, _, _)| id == a)?.2;
        let (x, y) = match l.side.as_str() {
            "bottom-start" => (ar.x, ar.y + ar.h + ANCHOR_GAP),
            "bottom-end" => (ar.x + ar.w - w, ar.y + ar.h + ANCHOR_GAP),
            "top-start" => (ar.x, ar.y - h - ANCHOR_GAP),
            "top-end" => (ar.x + ar.w - w, ar.y - h - ANCHOR_GAP),
            _ => return None,
        };
        return Some(Rect { x, y, w, h });
    }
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

fn collect_ids(n: &Node, seen: &mut BTreeSet<String>, dup: &mut BTreeSet<String>) {
    if !seen.insert(n.id.clone()) {
        dup.insert(n.id.clone());
    }
    for c in &n.children {
        collect_ids(c, seen, dup);
    }
}

pub(crate) fn collect_all_nodes<'n>(n: &'n Node, out: &mut Vec<&'n Node>) {
    collect_all(n, out)
}

fn collect_all<'n>(n: &'n Node, out: &mut Vec<&'n Node>) {
    out.push(n);
    for c in &n.children {
        collect_all(c, out);
    }
}

fn collect_interactive<'n>(n: &'n Node, out: &mut Vec<&'n Node>) {
    if matches!(
        n.kind,
        Kind::Button | Kind::Input | Kind::Toggle | Kind::Select
    ) {
        out.push(n);
    }
    for c in &n.children {
        collect_interactive(c, out);
    }
}

fn kind_name(k: &Kind) -> &'static str {
    match k {
        Kind::Button => "button",
        Kind::Input => "input",
        Kind::Toggle => "toggle",
        Kind::Select => "select",
        Kind::Progress => "progress",
        Kind::Image => "image",
        Kind::Island => "island",
        Kind::Canvas => "canvas",
        Kind::Shape => "shape",
        Kind::Icon => "icon",
        Kind::Text => "text",
        Kind::Stack => "stack",
        Kind::Row => "row",
        Kind::Layer => "layer",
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
    // a URL is another way in: every routed state (and the not-found page) is an entry point
    for r in &m.routes {
        if r.redirect.is_none() && m.states.contains_key(&r.state) && !out.contains_key(&r.state) {
            out.insert(r.state.clone(), vec![format!("url: {}", r.path)]);
            queue.push_back(r.state.clone());
        }
    }
    if let Some(nf) = &m.not_found {
        if m.states.contains_key(nf) && !out.contains_key(nf) {
            out.insert(nf.clone(), vec!["url: (unknown address)".to_string()]);
            queue.push_back(nf.clone());
        }
    }
    while let Some(s) = queue.pop_front() {
        let mut edges: Vec<(String, String)> = m.states[&s]
            .on
            .iter()
            .map(|(e, t)| (e.clone(), t.clone()))
            .collect();
        for (event, branches) in &m.states[&s].guards {
            edges.extend(branches.iter().map(|b| (event.clone(), b.to.clone())));
        }
        for (event, target) in &edges {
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

/// The condition under which branch `i` is taken: its own `if` and the negation of every earlier one.
pub(crate) fn branch_cond(bs: &[crate::model::Branch], i: usize) -> Option<crate::model::WhenExpr> {
    use crate::model::WhenExpr;
    let mut conds: Vec<WhenExpr> = Vec::new();
    if let Some(c) = &bs[i].cond {
        conds.push(c.clone());
    }
    for e in &bs[..i] {
        if let Some(c) = &e.cond {
            conds.push(WhenExpr::Not(Box::new(c.clone())));
        }
    }
    (!conds.is_empty()).then_some(WhenExpr::All(conds))
}

/// Keep only the sender args a guard on `$arg` lets through (top-level `all` of `equals` / `atLeast`).
pub(crate) fn narrow_args(c: &crate::model::WhenExpr, args: &mut Vec<String>) {
    use crate::model::{Atom, WhenExpr};
    match c {
        WhenExpr::Atom(a, want) => match Atom::parse(a) {
            Atom::Equals(k, v) if k == "$arg" => args.retain(|x| (x == &v) == *want),
            Atom::AtLeast(k, n) if k == "$arg" => {
                args.retain(|x| x.parse::<f64>().is_ok_and(|x| (x >= n) == *want));
            }
            _ => {}
        },
        WhenExpr::All(v) => v.iter().for_each(|e| narrow_args(e, args)),
        WhenExpr::Not(inner) => {
            if let WhenExpr::Atom(a, want) = &**inner {
                narrow_args(&WhenExpr::Atom(a.clone(), !want), args);
            }
        }
        _ => {}
    }
}

/// Narrow the interval of int `key` by the top-level `key >= n` (or its negation) conditions of a guard.
pub(crate) fn narrow(c: &crate::model::WhenExpr, key: &str, lo: &mut f64, hi: &mut f64) {
    use crate::model::{Atom, WhenExpr};
    match c {
        WhenExpr::Atom(a, want) => {
            if let Atom::AtLeast(k, n) = Atom::parse(a) {
                if k == key {
                    if *want {
                        *lo = lo.max(n);
                    } else {
                        *hi = hi.min(n - 1.0);
                    }
                }
            }
        }
        WhenExpr::All(v) => v.iter().for_each(|e| narrow(e, key, lo, hi)),
        WhenExpr::Not(inner) => {
            if let WhenExpr::Atom(a, want) = &**inner {
                narrow(&WhenExpr::Atom(a.clone(), !want), key, lo, hi);
            }
        }
        _ => {}
    }
}

/// How to repair a transition that may leave the invariant of its target (SUI0127): for a relative
/// `set` the guard that keeps the value inside, otherwise the `set` to add.
fn invariant_help(key: &str, inv: &crate::model::Inv, op: Option<&str>, to: &str) -> String {
    use crate::model::{parse_op, Inv, SetOp};
    let fallback = format!(
        "add a `set` for `{key}` on this transition that lands inside the invariant of `{to}`, or widen `with` of `{to}`"
    );
    let (Inv::Range(lo, hi), Some(op)) = (inv, op) else {
        return fallback;
    };
    match parse_op(op) {
        Some(SetOp::Add(d)) if d < 0.0 => format!(
            "`{op}` can step below {lo}: guard the transition so it only runs while `{key}` is at least {}              (a branch `{{ if: {{ key: \"{key}\", is: \"atLeast\", n: {} }}, to: \"...\", set: {{ {key}: \"{op}\" }} }}`              followed by a branch for the other case, such as moving to another state), or widen `with` of `{to}`",
            lo - d,
            lo - d
        ),
        Some(SetOp::Add(d)) if d > 0.0 => format!(
            "`{op}` can step above {hi}: guard the transition so it only runs while `{key}` is at most {}              (a branch `{{ if: {{ key: \"{key}\", is: \"atMost\", n: {} }}, to: \"...\", set: {{ {key}: \"{op}\" }} }}`              followed by a branch for the other case), or widen `with` of `{to}`",
            hi - d,
            hi - d
        ),
        Some(SetOp::Assign(_)) => format!("assign a number between {lo} and {hi} to `{key}`, or widen `with` of `{to}`"),
        _ => fallback,
    }
}

/// Ids a layer covers on purpose; `None` means "everything" (mayCover "all" or a scrim).
fn covers(l: &Node) -> Option<&[String]> {
    if l.cover_all || l.scrim {
        None
    } else {
        Some(&l.may_cover)
    }
}

fn subtree_has(n: &Node, id: &str) -> bool {
    n.id == id || n.children.iter().any(|c| subtree_has(c, id))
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
        let guarded: Vec<(&String, &String)> = s
            .guards
            .iter()
            .flat_map(|(e, bs)| bs.iter().map(move |b| (e, &b.to)))
            .collect();
        for (event, target) in s.on.iter().chain(guarded) {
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
        // SUI-SPEC-M-EVENTS: every button (and input with onInput) must send an event this state
        // handles, unless a layer covers it on purpose (then it is inert).
        // only controls that exist in some realisable variant (conditions + state invariants) count
        let variant_nodes: Vec<Node> =
            view_variants(&s.view, &m.context, &m.ints, &m.choices, &s.invariants)
                .iter()
                .flat_map(|v| {
                    let mut o = Vec::new();
                    collect_interactive(&v.2, &mut o);
                    o.into_iter().cloned().collect::<Vec<Node>>()
                })
                .collect();
        let mut seen_ids = BTreeSet::new();
        let interactive: Vec<&Node> = variant_nodes
            .iter()
            .filter(|n| seen_ids.insert(n.id.clone()))
            .collect();
        let mut layers = Vec::new();
        collect_layers(&s.view, &mut layers);
        let inert = |id: &String| {
            layers.iter().any(|l| match covers(l) {
                None => !subtree_has(l, id),
                Some(ids) => ids.contains(id),
            })
        };
        // one diagnostic per unhandled event, naming every control that sends it
        let mut unhandled: BTreeMap<&String, Vec<&Node>> = BTreeMap::new();
        for b in interactive {
            let event = match b.kind {
                Kind::Button => Some(&b.on_press),
                _ => b.on_input.as_ref(),
            };
            if let Some(event) = event {
                if !inert(&b.id) && !s.on.contains_key(event) {
                    unhandled.entry(event).or_default().push(b);
                }
            }
        }
        for (event, senders) in unhandled {
            let first = senders[0];
            let who = if senders.len() == 1 {
                format!("{} `{}`", kind_name(&first.kind), first.id)
            } else {
                let ids: Vec<String> = senders
                    .iter()
                    .take(5)
                    .map(|b| format!("`{}`", b.id))
                    .collect();
                let more = if senders.len() > 5 { ", ..." } else { "" };
                format!(
                    "{} controls ({}{more}; {} in total)",
                    senders.len(),
                    ids.join(", "),
                    senders.len()
                )
            };
            let verb = if senders.len() == 1 { "sends" } else { "send" };
            emit(
                "SUI0107",
                Severity::Error,
                first.offset,
                format!("{who} {verb} `{event}`, which state `{name}` does not handle"),
                format!("add `{event}: \"<next state>\"` to `on` of state `{name}` (use the state itself for a no-op), or change the event name; buttons that differ only by a value can share one event with an `arg` and `set: {{ key: \"$arg\" }}`"),
                vec![],
            );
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
    // SUI0114 unknown variant; SUI0115 text that cannot wrap deterministically.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for t in all.into_iter().filter(|t| t.kind == Kind::Text) {
            if variant_metrics(&t.variant).is_none() {
                emit(
                    "SUI0114",
                    Severity::Error,
                    t.offset,
                    format!(
                        "text `{}` has unknown variant `{}` in state `{name}`",
                        t.id, t.variant
                    ),
                    format!(
                        "use one of: {}",
                        VARIANTS.iter().map(|v| v.0).collect::<Vec<_>>().join(", ")
                    ),
                    vec![],
                );
            }
            if t.wrap {
                let problem = match t.cols {
                    None => Some("`wrap` needs a `cols` width".to_string()),
                    Some(c) if c > 30.0 => {
                        Some(format!("wrapping boxes are limited to 30 columns, got {c}"))
                    }
                    Some(c) => wrap_lines(&t.label, c).err(),
                };
                if let Some(p) = problem {
                    emit(
                        "SUI0115",
                        Severity::Error,
                        t.offset,
                        format!("text `{}` cannot wrap in state `{name}`: {p}", t.id),
                        "give `cols` (at most 30) and keep Latin words within it, or remove `wrap`"
                            .into(),
                        vec![],
                    );
                }
            }
        }
    }
    // SUI0119: `fill` children of a row need a row of definite width, i.e. a `fill` row.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for r in all.into_iter().filter(|r| r.kind == Kind::Row && !r.fill) {
            for c in r.children.iter().filter(|c| c.fill) {
                emit(
                    "SUI0119",
                    Severity::Error,
                    c.offset,
                    format!("`{}` is `fill` inside row `{}`, which is not `fill`, in state `{name}`", c.id, r.id),
                    format!("add `fill: true` to row `{}` (its children then share the width), or remove `fill` from `{}`", r.id, c.id),
                    vec![],
                );
            }
        }
    }
    // SUI0109: text with a fixed `cols` box must fit its content.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for t in all {
            if let (Kind::Text | Kind::Button, Some(cols)) = (&t.kind, t.cols) {
                // a bounded text with a declared overflow policy may be cut off on purpose
                let accepted = t.data_text && t.overflow.is_some();
                if !t.wrap && !accepted && cells(&t.label) > cols {
                    emit(
                        "SUI0109",
                        Severity::Error,
                        t.offset,
                        format!(
                            "text `{}` needs {} columns but cols is {cols} in state `{name}`",
                            t.id,
                            cells(&t.label)
                        ),
                        "increase `cols` or omit it to size the text to its content".into(),
                        vec![],
                    );
                }
            }
        }
    }
    // SUI0110: bound inputs must name a declared context key.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for i in all {
            if let (Kind::Input | Kind::Toggle | Kind::Select, Some(key)) = (&i.kind, &i.bind) {
                // a text input may also edit an int: the typed digits are clamped to its range
                let int_input = i.kind == Kind::Input && m.ints.contains_key(key);
                if !m.context.contains_key(key) && !int_input {
                    emit(
                        "SUI0110",
                        Severity::Error,
                        i.offset,
                        format!("input `{}` binds to `{key}`, which machine `{}` does not declare in `context` (state `{name}`)", i.id, m.id),
                        format!("add `{key}: \"\"` to the machine's `context`, or bind to one of: {}", m.context.keys().cloned().collect::<Vec<_>>().join(", ")),
                        vec![],
                    );
                }
            }
        }
    }
    // SUI0121: a select needs distinct options and an initial value that is one of them.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for n in all.into_iter().filter(|n| n.kind == Kind::Select) {
            let uniq: BTreeSet<&String> = n.options.iter().collect();
            let initial = n.bind.as_ref().and_then(|k| m.context.get(k));
            let outside = n
                .bind
                .as_ref()
                .and_then(|k| m.choices.get(k))
                .and_then(|c| {
                    n.options
                        .iter()
                        .find(|o| !c.options.contains(o))
                        .map(|o| format!("option `{o}` is not an option of the bound choice"))
                });
            let problem = if let Some(o) = outside {
                Some(o)
            } else if n.options.is_empty() {
                Some("it has no options".to_string())
            } else if uniq.len() != n.options.len() {
                Some("its options are not distinct".to_string())
            } else {
                initial.filter(|v| !n.options.contains(v)).map(|v| {
                    format!(
                        "the initial value `{v}` of `{}` is not one of its options",
                        n.bind.clone().unwrap_or_default()
                    )
                })
            };
            if let Some(p) = problem {
                emit(
                    "SUI0121",
                    Severity::Error,
                    n.offset,
                    format!("select `{}` is invalid in state `{name}`: {p}", n.id),
                    "give 1+ distinct options and initialise the bound context key to one of them"
                        .into(),
                    vec![],
                );
            }
        }
    }
    // SUI0123: bounded integers (SUI-SPEC-M-INT-CONTEXT): sane ranges and valid `set` operations.
    for (key, spec) in &m.ints {
        if spec.min > spec.max || spec.value_out_of_range() {
            emit(
                "SUI0123",
                Severity::Error,
                m.offset,
                format!(
                    "int `{key}` has value {} outside {}..{}",
                    spec.initial, spec.min, spec.max
                ),
                "use min <= value <= max".into(),
                vec![],
            );
        }
    }
    // SUI0123: bounded texts (SUI-SPEC-M-TEXT-BOUND): a sane maxLen, an initial value and literal `set`s inside it.
    for (key, spec) in &m.strings {
        let len = spec.initial.chars().count() as f64;
        if spec.max_len < 1.0 || spec.max_len.fract() != 0.0 || spec.max_len > 10000.0 {
            emit(
                "SUI0123",
                Severity::Error,
                m.offset,
                format!(
                    "text `{key}` has maxLen {}, which is not an integer in 1..=10000",
                    spec.max_len
                ),
                "use t.text({ value: \"\", maxLen: 40 })".into(),
                vec![],
            );
        } else if len > spec.max_len {
            emit(
                "SUI0123",
                Severity::Error,
                m.offset,
                format!(
                    "text `{key}` starts with {len} characters but maxLen is {}",
                    spec.max_len
                ),
                "shorten `value` or raise `maxLen`".into(),
                vec![],
            );
        }
    }
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        let branch_sets = s
            .guards
            .iter()
            .flat_map(|(e, bs)| bs.iter().map(move |b| (e, &b.set)));
        for (event, ops) in s.sets.iter().chain(branch_sets) {
            for (key, op) in ops {
                let Some(spec) = m.strings.get(key) else {
                    continue;
                };
                let mut too_long: Vec<(u32, String)> = Vec::new();
                if let Some(lit) = op.strip_prefix('=') {
                    if lit.chars().count() as f64 > spec.max_len {
                        too_long.push((s.offset, format!("the literal `{lit}`")));
                    }
                } else if op == "$arg" {
                    for b in all
                        .iter()
                        .filter(|b| b.kind == Kind::Button && &b.on_press == event)
                    {
                        if let Some(arg) = &b.arg {
                            if arg.chars().count() as f64 > spec.max_len {
                                too_long.push((
                                    b.offset,
                                    format!("button `{}` sends the arg `{arg}`", b.id),
                                ));
                            }
                        }
                    }
                }
                for (offset, what) in too_long {
                    emit(
                        "SUI0123",
                        Severity::Error,
                        offset,
                        format!("`set` of event `{event}` in state `{name}`: {what} is longer than maxLen {} of `{key}`", spec.max_len),
                        "shorten the value or raise maxLen of the text".into(),
                        vec![],
                    );
                }
            }
        }
    }
    for (key, c) in &m.choices {
        let uniq: BTreeSet<&String> = c.options.iter().collect();
        if c.options.is_empty() || uniq.len() != c.options.len() || !c.options.contains(&c.initial)
        {
            emit(
                "SUI0123",
                Severity::Error,
                m.offset,
                format!(
                    "choice `{key}` needs distinct options that include its initial value `{}`",
                    c.initial
                ),
                "use choice({ value: \"A\", options: [\"A\", \"B\"] })".into(),
                vec![],
            );
        }
    }
    for (name, s) in &m.states {
        let branch_sets: Vec<(&String, &BTreeMap<String, String>)> = s
            .guards
            .iter()
            .flat_map(|(e, bs)| bs.iter().map(move |b| (e, &b.set)))
            .collect();
        for (event, ops) in s.sets.iter().chain(branch_sets) {
            for (key, op) in ops {
                if let Some(choice) = m.choices.get(key) {
                    // a choice takes a literal option or the pressed button's arg, always one of its options
                    let mut all = Vec::new();
                    collect_all(&s.view, &mut all);
                    let bad: Option<(u32, String)> = if op == "$arg" {
                        all.iter()
                            .filter(|n| n.kind == Kind::Button && &n.on_press == event)
                            .find(|b| b.arg.as_ref().is_none_or(|a| !choice.options.contains(a)))
                            .map(|b| (b.offset, format!("button `{}` sends arg {:?}, which is not an option of `{key}`", b.id, b.arg)))
                    } else if let Some(lit) = op.strip_prefix('=') {
                        (!choice.options.iter().any(|o| o == lit))
                            .then(|| (s.offset, format!("`{lit}` is not an option of `{key}`")))
                    } else {
                        Some((s.offset, format!("`{op}` is not valid for the choice `{key}` (use an option or \"$arg\")")))
                    };
                    if let Some((offset, msg)) = bad {
                        emit(
                            "SUI0123",
                            Severity::Error,
                            offset,
                            format!("`set` of event `{event}` in state `{name}`: {msg}"),
                            format!("options of `{key}`: {}", choice.options.join(", ")),
                            vec![],
                        );
                    }
                    continue;
                }
                // a plain string key (input, toggle) takes a literal or the pressed button's arg
                if m.context.contains_key(key) && !m.ints.contains_key(key) {
                    let mut all = Vec::new();
                    collect_all(&s.view, &mut all);
                    let bad: Option<(u32, String)> = if op == "$arg" {
                        all.iter()
                            .filter(|n| n.kind == Kind::Button && &n.on_press == event)
                            .find(|b| b.arg.is_none())
                            .map(|b| {
                                (
                                    b.offset,
                                    format!("button `{}` sends `{event}` without an `arg`", b.id),
                                )
                            })
                    } else if op.starts_with('=') {
                        None
                    } else {
                        Some((s.offset, format!("`{op}` cannot add to the string `{key}`; assign a text, e.g. set: {{ {key}: \"\" }}")))
                    };
                    if let Some((offset, msg)) = bad {
                        emit(
                            "SUI0123",
                            Severity::Error,
                            offset,
                            format!("`set` of event `{event}` in state `{name}`: {msg}"),
                            "use a text literal (\"\" clears an input, \"on\" switches a toggle on) or \"$arg\"".into(),
                            vec![],
                        );
                    }
                    continue;
                }
                if op == "$arg" {
                    let mut all = Vec::new();
                    collect_all(&s.view, &mut all);
                    let senders: Vec<&&Node> = all
                        .iter()
                        .filter(|n| n.kind == Kind::Button && &n.on_press == event)
                        .collect();
                    let spec = m.ints.get(key);
                    let bad = senders.iter().find(|b| {
                        b.arg
                            .as_ref()
                            .and_then(|a| a.parse::<f64>().ok())
                            .is_none_or(|a| spec.is_none_or(|sp| a < sp.min || a > sp.max))
                    });
                    if let Some(b) = bad {
                        emit(
                            "SUI0123",
                            Severity::Error,
                            b.offset,
                            format!(
                                "button `{}` sends `{event}` with arg {:?}, but `set: {{ {key}: \"$arg\" }}` in state `{name}` needs a number within the int's range",
                                b.id, b.arg
                            ),
                            "give every sender of the event a numeric `arg` inside min..max of the int".into(),
                            vec![],
                        );
                    }
                    continue;
                }
                let problem = if !m.ints.contains_key(key) {
                    Some(format!(
                        "`{key}` is not an int or choice in `context` (ints: {})",
                        m.ints.keys().cloned().collect::<Vec<_>>().join(", ")
                    ))
                } else if !op.starts_with("fn:") && crate::model::parse_op(op).is_none() {
                    Some(format!("`{op}` is not +n, -n or a number"))
                } else {
                    None
                };
                if let Some(p) = problem {
                    emit(
                        "SUI0123",
                        Severity::Error,
                        s.offset,
                        format!("`set` of event `{event}` in state `{name}`: {p}"),
                        "declare the key as int({ value, min, max }) in `context` and use \"+1\", \"-1\" or a number".into(),
                        vec![],
                    );
                }
            }
        }
    }
    // SUI0150 / SUI0151: every control has an accessible name (SUI-SPEC-M-A11Y).
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for n in all {
            match n.kind {
                Kind::Button if n.label.is_empty() && n.parts.is_empty() => emit(
                    "SUI0150",
                    Severity::Error,
                    n.offset,
                    format!("button `{}` has no label in state `{name}`: a screen reader announces nothing", n.id),
                    "give the button a `label` that says what it does (\"Delete\", not \"\")".into(),
                    vec![],
                ),
                Kind::Input if n.label.is_empty() => emit(
                    "SUI0151",
                    Severity::Error,
                    n.offset,
                    format!("input `{}` has no accessible name in state `{name}`: placeholder text disappears and is not a label", n.id),
                    "add `label: \"Email\"` (announced by screen readers) or at least a `placeholder`".into(),
                    vec![],
                ),
                _ => {}
            }
        }
    }
    // SUI0152 / SUI0153 / SUI0154: islands are trusted through a contract (SUI-SPEC-M-ISLAND).
    let mut island_count = 0usize;
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for n in all {
            let Some(isl) = &n.island else { continue };
            island_count += 1;
            for ev in &isl.events {
                if !s.on.contains_key(ev) {
                    emit(
                        "SUI0152",
                        Severity::Error,
                        n.offset,
                        format!("island `{}` sends the event `{ev}`, which state `{name}` does not handle", n.id),
                        format!("add `{ev}: \"<state>\"` to `on` of `{name}`, or remove it from the island's `events`"),
                        vec![],
                    );
                }
            }
            if isl.tested.is_none() {
                emit(
                    "SUI0153",
                    Severity::NeedsReview,
                    n.offset,
                    format!("island `{}` ({}) is trusted without a contract test", n.id, isl.component),
                    format!("add `tested: \"<path of the browser contract test>\"` to the island, or have a human review `{}`", n.id),
                    vec![],
                );
            }
        }
    }
    if let Some(max) = rules.max_islands {
        if island_count > max as usize {
            emit(
                "SUI0154",
                Severity::Error,
                m.offset,
                format!("{island_count} islands, but rules.yaml `max_islands` is {max}"),
                "replace an island with SafeUI nodes, or raise `max_islands` in rules.yaml (a human decision: every island is unchecked code)".into(),
                vec![],
            );
        }
    }
    // SUI0156: the cost of mounting a state is bounded by the nodes of its view (SUI-SPEC-M-BUDGET)
    if let Some(max) = rules.max_nodes {
        for (name, s) in &m.states {
            let mut all = Vec::new();
            collect_all(&s.view, &mut all);
            let conds = all.iter().filter(|n| n.when.is_some()).count();
            if all.len() > max as usize {
                emit(
                    "SUI0156",
                    Severity::Error,
                    s.view.offset,
                    format!("state `{name}` mounts {} nodes ({conds} with a `when`), above rules.yaml `max_nodes` {max}", all.len()),
                    "split the screen into states, use a smaller list `max` or a scroll viewport, or raise `max_nodes` deliberately".into(),
                    vec![],
                );
            }
        }
    }
    // SUI0160 / SUI0161 / SUI0162: shapes stay inside their canvas for every value of the ints they are bound to
    // (an interval proof, not an enumeration), are draggable only through int keys, fill with palette tokens, and
    // send events their state handles (SUI-SPEC-M-CANVAS).
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        fn shape_ids<'a>(n: &'a Node, out: &mut BTreeSet<&'a str>) {
            for c in n.children.iter().filter(|c| c.kind == Kind::Shape) {
                out.insert(c.id.as_str());
                shape_ids(c, out);
            }
        }
        let mut in_canvas: BTreeSet<&str> = BTreeSet::new();
        for cv in all.iter().filter(|n| n.kind == Kind::Canvas) {
            shape_ids(cv, &mut in_canvas);
        }
        for n in &all {
            if n.kind == Kind::Shape && !in_canvas.contains(n.id.as_str()) {
                emit(
                    "SUI0162",
                    Severity::Error,
                    n.offset,
                    format!("shape `{}` in state `{name}` is not a direct child of a canvas", n.id),
                    "put the shape in canvas({ ..., children: [shape(...)] }); shapes have no flow position of their own".into(),
                    vec![],
                );
            }
            let Some(sp) = &n.shape else { continue };
            for ev in [
                Some(&n.on_press).filter(|e| !e.is_empty()),
                sp.on_moved.as_ref(),
                sp.on_grab.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                if !s.on.contains_key(ev) {
                    emit(
                        "SUI0107",
                        Severity::Error,
                        n.offset,
                        format!("shape `{}` sends `{ev}`, which state `{name}` does not handle", n.id),
                        format!("add `{ev}: \"<next state>\"` to `on` of state `{name}` (use the state itself for a no-op)"),
                        vec![],
                    );
                }
            }
            if let Some(key) = &sp.fill_by {
                match m.choices.get(key) {
                    None => emit(
                        "SUI0161",
                        Severity::Error,
                        n.offset,
                        format!(
                            "shape `{}` fills by `{key}`, which is not a choice in `context`",
                            n.id
                        ),
                        "declare it as choice({ value, options: [palette names] })".into(),
                        vec![],
                    ),
                    Some(c) => {
                        for o in c.options.iter().filter(|o| !rules.palette.contains(o)) {
                            emit(
                                "SUI0161",
                                Severity::Error,
                                n.offset,
                                format!("shape `{}` fills by `{key}`, but its option `{o}` is not a palette colour", n.id),
                                format!("use palette names only: {}", rules.palette.join(", ")),
                                vec![],
                            );
                        }
                    }
                }
            }
            if sp.draggable {
                if sp.drag_x.is_none() && sp.drag_y.is_none() {
                    emit(
                        "SUI0160",
                        Severity::Error,
                        n.offset,
                        format!("shape `{}` is draggable, but there is no int key to move (its x and y are not int keys and `draggable` names none)", n.id),
                        "write x: { key: \"ax\" }, y: { key: \"ay\" } with ints declared in `context`, or draggable: { x: \"key\", y: \"key\" } to move other ints (a resize handle)".into(),
                        vec![],
                    );
                }
                for k in sp.drag_x.iter().chain(sp.drag_y.iter()) {
                    if !m.ints.contains_key(k) || m.derived.contains_key(k) {
                        emit(
                            "SUI0160",
                            Severity::Error,
                            n.offset,
                            format!("shape `{}` drags `{k}`, which is not an int the pointer can set (declare it with t.int; a derived int is computed)", n.id),
                            "drag plain t.int keys; show derived values with other shapes".into(),
                            vec![],
                        );
                    }
                }
            }
        }
        // the proof is the same at every level: a child stays inside its container for every value of its keys; a
        // group's container size is the smallest its own w and h can be
        type Emit<'a> = dyn FnMut(&str, Severity, u32, String, String, Vec<String>) + 'a;
        fn prove(m: &Machine, name: &str, container: &Node, (cw, ch): (f64, f64), emit: &mut Emit) {
            for c in container.children.iter().filter(|c| c.kind == Kind::Shape) {
                let Some(sp) = &c.shape else { continue };
                let mut range = |d: &crate::model::Dim, what: &str| -> Option<(f64, f64)> {
                    match d {
                        crate::model::Dim::Const(v) => Some((*v, *v)),
                        crate::model::Dim::Key(k) => match m.ints.get(k) {
                            Some(i) => Some((i.min, i.max)),
                            None => {
                                emit(
                                    "SUI0160",
                                    Severity::Error,
                                    c.offset,
                                    format!("shape `{}`: `{what}` is bound to `{k}`, which is not an int in `context`", c.id),
                                    format!("declare {k}: t.int({{ value, min, max }})"),
                                    vec![],
                                );
                                None
                            }
                        },
                    }
                };
                let (Some(x), Some(y), Some(w), Some(h)) = (
                    range(&sp.x, "x"),
                    range(&sp.y, "y"),
                    range(&sp.w, "w"),
                    range(&sp.h, "h"),
                ) else {
                    continue;
                };
                for (axis, (lo, hi), (sl, sh), limit) in [("x", x, w, cw), ("y", y, h, ch)] {
                    if lo < 0.0 || hi + sh > limit || sl < 0.0 {
                        emit(
                            "SUI0160",
                            Severity::Error,
                            c.offset,
                            format!(
                                "shape `{}` in `{}` (state `{name}`) can leave it: {axis} is {lo}..{hi} and its size up to {sh}, but the container is {limit} wide in {axis}",
                                c.id, container.id
                            ),
                            format!("narrow the int range of the {axis} key to 0..{} (container size minus the shape's size), or shrink the shape", limit - sh),
                            vec![],
                        );
                    }
                }
                if !c.children.is_empty() {
                    prove(m, name, c, (w.0, h.0), emit);
                }
            }
        }
        for cv in all.iter().filter(|n| n.kind == Kind::Canvas) {
            let content = cv
                .canvas_view
                .as_ref()
                .map_or((cv.width.unwrap_or(0.0), cv.height.unwrap_or(0.0)), |v| {
                    (v.content_w, v.content_h)
                });
            prove(m, name, cv, content, &mut emit);
            // zoom and pan keys are plain ints with sane ranges
            if let Some(v) = &cv.canvas_view {
                if let Some(z) = &v.zoom {
                    match m.ints.get(z) {
                        Some(i) if i.min >= 10.0 => {}
                        _ => emit(
                            "SUI0165",
                            Severity::Error,
                            cv.offset,
                            format!("canvas `{}`: zoom is bound to `{z}`, which must be a t.int in percent with min >= 10", cv.id),
                            "declare zoom: t.int({ value: 100, min: 25, max: 400 })".into(),
                            vec![],
                        ),
                    }
                }
                for (k, content_size) in [(&v.pan_x, v.content_w), (&v.pan_y, v.content_h)] {
                    if let Some(k) = k {
                        match m.ints.get(k) {
                            Some(i) if i.min >= 0.0 && i.max <= content_size => {}
                            _ => emit(
                                "SUI0165",
                                Severity::Error,
                                cv.offset,
                                format!("canvas `{}`: pan is bound to `{k}`, which must be a t.int within 0..{content_size} (the content size)", cv.id),
                                format!("declare {k}: t.int({{ value: 0, min: 0, max: {content_size} }})"),
                                vec![],
                            ),
                        }
                    }
                }
            }
        }
    }
    // SUI0163 / SUI0164: keyboard shortcuts parse, do not fire while typing, and send events the state handles
    // (SUI-SPEC-M-KEYS).
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        let has_input = all.iter().any(|n| n.kind == Kind::Input);
        for (chord, ev) in &s.keys {
            if let Err(why) = crate::model::normalize_chord(chord) {
                emit(
                    "SUI0163",
                    Severity::Error,
                    s.offset,
                    format!("shortcut `{chord}` in state `{name}`: {why}"),
                    "write chords like `ctrl+z`, `shift+ArrowLeft`, `Delete`, `Escape`".into(),
                    vec![],
                );
                continue;
            }
            let plain_printable = !chord.contains('+') && chord.chars().count() == 1;
            if has_input && plain_printable {
                emit(
                    "SUI0163",
                    Severity::Error,
                    s.offset,
                    format!("shortcut `{chord}` in state `{name}` would fire while the user types in an input"),
                    "use a modifier (ctrl+, alt+) or a named key (Escape, Delete), or remove the input from this state".into(),
                    vec![],
                );
            }
            if !s.on.contains_key(ev) {
                emit(
                    "SUI0164",
                    Severity::Error,
                    s.offset,
                    format!("shortcut `{chord}` in state `{name}` sends `{ev}`, which the state does not handle"),
                    format!("add `{ev}: \"<next state>\"` to `on` of state `{name}`, or change the shortcut"),
                    vec![],
                );
            }
        }
    }
    // SUI0138: a list's length is an int that cannot exceed the number of items the list has (SUI-SPEC-M-LIST).
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        let mut reported: BTreeSet<(String, u64)> = BTreeSet::new();
        for n in all {
            let Some((key, max)) = &n.list else { continue };
            // every item of an `each` carries the marker: report a count once
            if !reported.insert((key.clone(), *max as u64)) {
                continue;
            }
            let problem = match m.ints.get(key) {
                None => Some(format!("`{key}` is not an int declared in `context`")),
                Some(i) if i.min < 0.0 => Some(format!("`{key}` can be negative (min {})", i.min)),
                Some(i) if i.max > *max => Some(format!(
                    "`{key}` can be {} but the list has at most {max} items, so the extra items would never be shown",
                    i.max
                )),
                Some(_) => None,
            };
            if let Some(p) = problem {
                emit(
                    "SUI0138",
                    Severity::Error,
                    n.offset,
                    format!("list `{}` in state `{name}`: {p}", n.id),
                    format!("declare `{key}: t.int({{ value, min: 0, max: {max} }})` (or raise the list's max)"),
                    vec![],
                );
            }
        }
    }
    // SUI0125: `fillHeight` only on the root stack, and the content must fit the viewport height.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for n in all.iter().filter(|n| n.fill_height) {
            if n.id != s.view.id {
                emit(
                    "SUI0125",
                    Severity::Error,
                    n.offset,
                    format!("`fillHeight` on `{}` is only supported on the root stack of a state (`{}`), in state `{name}`", n.id, s.view.id),
                    "move `fillHeight` to the root stack and use `justify` to place its children".into(),
                    vec![],
                );
            } else {
                let natural = flow_size(n, false).1 + 2.0 * n.padding;
                if natural > f64::from(rules.viewport.height) {
                    emit(
                        "SUI0125",
                        Severity::Error,
                        n.offset,
                        format!("the content of `{}` is {natural}px tall but the viewport is {}px, in state `{name}`", n.id, rules.viewport.height),
                        "shorten the content or drop `fillHeight`".into(),
                        vec![],
                    );
                }
            }
        }
    }
    // SUI0127: state invariants (SUI-SPEC-M-STATE-INVARIANTS) are well formed and every way into a
    // state keeps them (interval reasoning over the int/choice values reachable from the source).
    {
        use crate::model::{parse_op, Inv, SetOp};
        let full = |k: &str| -> Option<(f64, f64)> { m.ints.get(k).map(|i| (i.min, i.max)) };
        // the values `key` can have in `state`: its invariant, else the whole declaration
        let int_range = |state: &str, k: &str| -> Option<(f64, f64)> {
            match m.states.get(state).and_then(|s| s.invariants.get(k)) {
                Some(Inv::Range(lo, hi)) => Some((*lo, *hi)),
                _ => full(k),
            }
        };
        let choice_set = |state: &str, k: &str| -> Option<Vec<String>> {
            match m.states.get(state).and_then(|s| s.invariants.get(k)) {
                Some(Inv::OneOf(o)) => Some(o.clone()),
                _ => m.choices.get(k).map(|c| c.options.clone()),
            }
        };
        for (name, s) in &m.states {
            for (k, i) in &s.invariants {
                let ok = match (i, m.ints.get(k), m.choices.get(k)) {
                    (Inv::Range(lo, hi), Some(spec), _) => {
                        lo <= hi && *lo >= spec.min && *hi <= spec.max
                    }
                    (Inv::OneOf(o), _, Some(c)) => {
                        !o.is_empty() && o.iter().all(|x| c.options.contains(x))
                    }
                    _ => false,
                };
                if !ok {
                    emit(
                        "SUI0127",
                        Severity::Error,
                        s.offset,
                        format!("`with` of state `{name}` says `{k}` is {i:?}, which is not a valid range of an int or set of options of a choice declared in `context`"),
                        "use a number or [min, max] inside an int's range, or option names of a choice".into(),
                        vec![],
                    );
                }
            }
        }
        // the initial state's invariants must hold for the initial context
        if let Some(init) = m.states.get(&m.initial) {
            for (k, i) in &init.invariants {
                let bad = match i {
                    Inv::Range(lo, hi) => m
                        .ints
                        .get(k)
                        .is_some_and(|sp| sp.initial < *lo || sp.initial > *hi),
                    Inv::OneOf(o) => m.choices.get(k).is_some_and(|c| !o.contains(&c.initial)),
                };
                if bad {
                    emit(
                        "SUI0127",
                        Severity::Error,
                        init.offset,
                        format!("the initial state `{}` says `{k}` is {i:?}, but its initial value in `context` is outside that", m.initial),
                        "change the initial value or the `with` of the initial state".into(),
                        vec![],
                    );
                }
            }
        }
        // every transition into a state with invariants must keep them
        for (name, s) in &m.states {
            type Edge = (
                String,
                String,
                BTreeMap<String, String>,
                Option<crate::model::WhenExpr>,
            );
            let mut edges: Vec<Edge> = Vec::new();
            for (event, to) in &s.on {
                if let Some(bs) = s.guards.get(event) {
                    for (i, b) in bs.iter().enumerate() {
                        edges.push((
                            event.clone(),
                            b.to.clone(),
                            b.set.clone(),
                            branch_cond(bs, i),
                        ));
                    }
                } else {
                    edges.push((
                        event.clone(),
                        to.clone(),
                        s.sets.get(event).cloned().unwrap_or_default(),
                        None,
                    ));
                }
            }
            if let Some((_, to)) = &s.after {
                if let Some(bs) = s.guards.get("$after") {
                    for (i, b) in bs.iter().enumerate() {
                        edges.push((
                            "$after".into(),
                            b.to.clone(),
                            b.set.clone(),
                            branch_cond(bs, i),
                        ));
                    }
                } else {
                    edges.push((
                        "$after".into(),
                        to.clone(),
                        s.sets.get("$after").cloned().unwrap_or_default(),
                        None,
                    ));
                }
            }
            let mut all = Vec::new();
            collect_all(&s.view, &mut all);
            for (event, to, set, cond) in edges {
                let Some(target) = m.states.get(&to) else {
                    continue;
                };
                for (k, inv) in &target.invariants {
                    let mut senders: Vec<String> = all
                        .iter()
                        .filter(|n| n.kind == Kind::Button && n.on_press == event)
                        .filter_map(|n| n.arg.clone())
                        .collect();
                    // a guard on `$arg` decides which senders can take this branch
                    let had_senders = !senders.is_empty();
                    if let Some(c) = &cond {
                        narrow_args(c, &mut senders);
                    }
                    if had_senders && senders.is_empty() {
                        continue; // no button can take this branch: nothing to violate
                    }
                    let violation: Option<String> = match inv {
                        Inv::Range(lo, hi) => full(k).and_then(|(smin, smax)| {
                            if set.get(k).is_some_and(|o| o.starts_with("fn:")) {
                                return None; // checked by running the function (SUI-SPEC-M-FN-SET)
                            }
                            let (mut a, mut b) = int_range(name, k)?;
                            // a branch condition `key >= n` / `key < n` narrows the source values
                            if let Some(c) = &cond {
                                narrow(c, k, &mut a, &mut b);
                            }
                            let res = match set.get(k).and_then(|o| parse_op(o)) {
                                None => (a, b),
                                Some(SetOp::Assign(n)) => {
                                    (n.clamp(smin, smax), n.clamp(smin, smax))
                                }
                                Some(SetOp::Add(d)) => {
                                    ((a + d).clamp(smin, smax), (b + d).clamp(smin, smax))
                                }
                                Some(SetOp::FromArg) => {
                                    let nums: Vec<f64> =
                                        senders.iter().filter_map(|x| x.parse().ok()).collect();
                                    if nums.is_empty() {
                                        (smin, smax)
                                    } else {
                                        (
                                            nums.iter()
                                                .cloned()
                                                .fold(f64::INFINITY, f64::min)
                                                .clamp(smin, smax),
                                            nums.iter()
                                                .cloned()
                                                .fold(f64::NEG_INFINITY, f64::max)
                                                .clamp(smin, smax),
                                        )
                                    }
                                }
                            };
                            (res.0 < *lo || res.1 > *hi)
                                .then(|| format!("{k} can become {}..{}", res.0, res.1))
                        }),
                        Inv::OneOf(allowed) => choice_set(name, k).and_then(|src| {
                            let res: Vec<String> = match set.get(k).map(String::as_str) {
                                None => src,
                                Some("$arg") => {
                                    if senders.is_empty() {
                                        src
                                    } else {
                                        senders.iter().map(|x| (*x).clone()).collect()
                                    }
                                }
                                Some(op) => vec![op.trim_start_matches('=').to_string()],
                            };
                            let bad: Vec<&String> =
                                res.iter().filter(|v| !allowed.contains(v)).collect();
                            (!bad.is_empty()).then(|| {
                                format!(
                                    "{k} can become {}",
                                    bad.iter()
                                        .map(|b| b.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            })
                        }),
                    };
                    if let Some(v) = violation {
                        emit(
                            "SUI0127",
                            Severity::Error,
                            s.offset,
                            format!("`{event}` in state `{name}` goes to `{to}`, which guarantees `{k}` is {inv:?}, but {v}"),
                            invariant_help(k, inv, set.get(k).map(String::as_str), &to),
                            vec![],
                        );
                    }
                }
            }
        }
    }
    // SUI0128/SUI0129: images use allowed assets and every image/icon has alternative text.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for n in all
            .iter()
            .filter(|n| matches!(n.kind, Kind::Image | Kind::Icon))
        {
            let asset = n.asset.clone().unwrap_or_default();
            let known = if n.kind == Kind::Image {
                rules.assets.contains_key(&asset)
            } else {
                ICONS.contains(&asset.as_str())
            };
            if !known {
                let options = if n.kind == Kind::Image {
                    rules.assets.keys().cloned().collect::<Vec<_>>().join(", ")
                } else {
                    ICONS.join(", ")
                };
                emit(
                    "SUI0128",
                    Severity::Error,
                    n.offset,
                    format!(
                        "{} `{}` uses `{asset}`, which is not allowed in state `{name}`",
                        kind_name(&n.kind),
                        n.id
                    ),
                    format!(
                        "use one of: {}{}",
                        options,
                        if n.kind == Kind::Image {
                            " (rules.yaml `assets`)"
                        } else {
                            ""
                        }
                    ),
                    vec![],
                );
            }
            let (w, h) = size(n);
            if n.label.trim().is_empty() || w <= 0.0 || h <= 0.0 || w > 2000.0 || h > 2000.0 {
                emit(
                    "SUI0129",
                    Severity::Error,
                    n.offset,
                    format!("{} `{}` needs non-empty alternative text and a size of 1..2000px (it is {w}x{h}, alt {:?}) in state `{name}`", kind_name(&n.kind), n.id, n.label),
                    "describe what the picture shows in `alt` (or `label` for icons) so it can be read aloud".into(),
                    vec![],
                );
            }
        }
    }
    // SUI0126: a guarded transition ends with an unconditional branch; its conditions use declared keys.
    for (name, s) in &m.states {
        for (event, branches) in &s.guards {
            if branches.last().is_some_and(|b| b.cond.is_some()) {
                emit(
                    "SUI0126",
                    Severity::Error,
                    s.offset,
                    format!("the guarded transition `{event}` of state `{name}` has no unconditional last branch, so some contexts have no target"),
                    "end the list with a branch without `if`, e.g. { to: \"same-state\" }".into(),
                    vec![],
                );
            }
            for b in branches {
                let mut atoms = BTreeSet::new();
                if let Some(c) = &b.cond {
                    c.atoms(&mut atoms);
                }
                for key in atoms.iter().flat_map(|a| {
                    crate::model::Atom::parse(a)
                        .keys()
                        .into_iter()
                        .map(String::from)
                        .collect::<Vec<_>>()
                }) {
                    // `$arg` is the pressed button's arg (SUI-SPEC-M-GUARD-ARG)
                    if key != "$arg" && !m.context.contains_key(&key) && !m.ints.contains_key(&key)
                    {
                        emit(
                            "SUI0110",
                            Severity::Error,
                            s.offset,
                            format!("the guard of `{event}` in state `{name}` uses `{key}`, which machine `{}` does not declare in `context`", m.id),
                            format!("declare `{key}` in `context`"),
                            vec![],
                        );
                    }
                }
            }
        }
    }
    // SUI0124: int-dependent text must be statically checkable (fixed cols, int keys, few values).
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for t in all {
            if let Some(p) = &t.parts_problem {
                emit(
                    "SUI0124",
                    Severity::Error,
                    t.offset,
                    format!("text `{}` cannot be checked in state `{name}`: {p}", t.id),
                    if p.contains("is not an int or choice") {
                        "declare the key in `context` as choice({ value, options: [...] }) (an enum, shown as the option) or int({ value, min, max }); a plain string has unbounded values, so its width cannot be checked".into()
                    } else {
                        "give `cols`, reference only int/choice keys with integer `times`/`plus`, and drop `wrap`".into()
                    },
                    vec![],
                );
            }
        }
    }
    // SUI0134 / SUI0123: a resource is owned by the environment, and every state that shows it renders
    // every state of it (SUI-SPEC-M-RESOURCE).
    for (name, s) in &m.states {
        for set in s
            .sets
            .values()
            .chain(s.guards.values().flatten().map(|b| &b.set))
        {
            for key in set
                .keys()
                .filter(|k| m.resources.contains_key(*k) || m.environment.contains(*k))
            {
                emit(
                    "SUI0123",
                    Severity::Error,
                    s.offset,
                    format!("`set` in state `{name}` assigns the resource `{key}`, whose value belongs to the environment"),
                    "remove it; a request is declared on the resource, and its result arrives as the resource's state".into(),
                    vec![],
                );
            }
        }
        let mut atoms = BTreeSet::new();
        collect_when_keys(&s.view, &mut atoms);
        for res in m.resources.keys() {
            let shown: Vec<String> = atoms
                .iter()
                .filter_map(|a| match crate::model::Atom::parse(a) {
                    crate::model::Atom::Equals(k, v) if &k == res => Some(v),
                    _ => None,
                })
                .collect();
            if shown.is_empty() {
                continue;
            }
            for need in m.resources[res].rendered() {
                let need = need.as_str();
                if !shown.iter().any(|v| v == need) {
                    emit(
                        "SUI0134",
                        Severity::Error,
                        s.view.offset,
                        format!("state `{name}` shows the resource `{res}` but renders nothing when it is `{need}`"),
                        format!("add a node with `when: {{ key: \"{res}\", is: \"equals\", value: \"{need}\" }}` (a spinner for loading, a message for empty, error and timeout)"),
                        vec![format!("state: {name}"), format!("{res}: {need}")],
                    );
                }
            }
        }
    }
    // SUI0173 / SUI0174: commands to the host name things that exist (SUI-SPEC-M-COMMANDS).
    for (name, s) in &m.states {
        for (event, cmds) in &s.commands {
            let Some(target) = s.on.get(event).and_then(|to| m.states.get(to)) else {
                continue;
            };
            for c in cmds {
                match c {
                    crate::model::Command::Focus(id) => {
                        let mut nodes = Vec::new();
                        collect_all_nodes(&target.view, &mut nodes);
                        let hit = nodes.iter().find(|n| &n.id == id);
                        let ok = hit.is_some_and(|n| {
                            matches!(
                                n.kind,
                                Kind::Button | Kind::Input | Kind::Select | Kind::Toggle
                            )
                        });
                        if !ok {
                            emit(
                                "SUI0173",
                                Severity::Error,
                                s.offset,
                                format!(
                                    "`{event}` in state `{name}` focuses `{id}`, which is {} in the state it leads to",
                                    if hit.is_some() { "not something that can take focus" } else { "not there" }
                                ),
                                "focus a button, input, select or toggle of the target state, by its id".into(),
                                vec![format!("state: {name}"), format!("event: {event}")],
                            );
                        }
                    }
                    crate::model::Command::Copy(key) => {
                        if !(m.context.contains_key(key)
                            || m.ints.contains_key(key)
                            || m.derived.contains_key(key))
                        {
                            emit(
                                "SUI0174",
                                Severity::Error,
                                s.offset,
                                format!("`{event}` in state `{name}` copies `{key}`, which is not declared"),
                                "copy a key of `context` or `derived`".into(),
                                vec![format!("state: {name}"), format!("event: {event}")],
                            );
                        }
                    }
                }
            }
        }
    }
    // SUI0175 / SUI0176: a file pick is rendered in every outcome and is declared completely (SUI-SPEC-M-FILE).
    for (name, s) in &m.states {
        let mut atoms = BTreeSet::new();
        collect_when_keys(&s.view, &mut atoms);
        for pick in m.files.keys() {
            let shown: Vec<String> = atoms
                .iter()
                .filter_map(|a| match crate::model::Atom::parse(a) {
                    crate::model::Atom::Equals(k, v) if &k == pick => Some(v),
                    _ => None,
                })
                .collect();
            if shown.is_empty() {
                continue;
            }
            for need in crate::model::FileSpec::RENDERED {
                if !shown.iter().any(|v| v == need) {
                    emit(
                        "SUI0175",
                        Severity::Error,
                        s.view.offset,
                        format!("state `{name}` shows the file pick `{pick}` but renders nothing when it is `{need}`"),
                        format!("add a node with `when: {{ key: \"{pick}\", is: \"equals\", value: \"{need}\" }}` (ready: the file's name or a preview; rejected.type and rejected.size: say what is accepted)"),
                        vec![format!("state: {name}"), format!("{pick}: {need}")],
                    );
                }
            }
        }
    }
    for (pick, spec) in &m.files {
        let mut problem = |msg: String, help: &str| {
            emit(
                "SUI0176",
                Severity::Error,
                m.offset,
                msg,
                help.into(),
                vec![format!("file: {pick}")],
            );
        };
        match &spec.pick {
            None => problem(
                format!("file pick `{pick}` declares no `pick` event, so nothing ever opens the picker"),
                "write fileInput({ pick: \"choose\", accept: [...], maxKb: 512 }) and handle that event in `on`",
            ),
            Some(ev) if !m.states.values().any(|s| s.on.contains_key(ev)) => problem(
                format!("file pick `{pick}` is started by the event `{ev}`, but no state handles it in `on`"),
                "add the event to `on` of the state that shows the pick",
            ),
            Some(_) => {}
        }
        if spec.accept.is_empty()
            || !spec
                .accept
                .iter()
                .all(|a| crate::model::FileSpec::well_formed(a))
        {
            problem(
                format!("file pick `{pick}` must list the media types it accepts, as `type/subtype` or `type/*`"),
                "accept: [\"image/png\", \"image/jpeg\"] (accepting everything is not a contract)",
            );
        }
        match spec.max_kb {
            Some(n) if (1.0..=102400.0).contains(&n) && n.fract() == 0.0 => {}
            _ => problem(
                format!("file pick `{pick}` needs `maxKb`, a whole number from 1 to 102400"),
                "state the largest file the app can handle, for example maxKb: 512",
            ),
        }
    }
    // SUI0170: every state that shows a socket renders every state of its connection (SUI-SPEC-M-SOCKET).
    for (name, s) in &m.states {
        let mut atoms = BTreeSet::new();
        collect_when_keys(&s.view, &mut atoms);
        for sock in m.sockets.keys() {
            let shown: Vec<String> = atoms
                .iter()
                .filter_map(|a| match crate::model::Atom::parse(a) {
                    crate::model::Atom::Equals(k, v) if &k == sock => Some(v),
                    _ => None,
                })
                .collect();
            if shown.is_empty() {
                continue;
            }
            for need in crate::model::SocketSpec::RENDERED {
                if !shown.iter().any(|v| v == need) {
                    emit(
                        "SUI0170",
                        Severity::Error,
                        s.view.offset,
                        format!("state `{name}` shows the socket `{sock}` but renders nothing when it is `{need}`"),
                        format!("add a node with `when: {{ key: \"{sock}\", is: \"equals\", value: \"{need}\" }}` (connecting: a spinner; reconnecting: say the data may be old; closed and failed: a way to connect again)"),
                        vec![format!("state: {name}"), format!("{sock}: {need}")],
                    );
                }
            }
        }
    }
    // SUI0171 / SUI0172: a socket is started by an event someone handles, and reconnection is bounded.
    for (sock, spec) in &m.sockets {
        match &spec.open {
            None => emit(
                "SUI0171",
                Severity::Error,
                m.offset,
                format!("socket `{sock}` declares no `open` event, so nothing ever connects it and it stays idle"),
                format!("write socket({{ open: \"connect-{sock}\", ... }}) and handle that event in `on` of the state that shows it"),
                vec![],
            ),
            Some(ev) if !m.states.values().any(|s| s.on.contains_key(ev)) => emit(
                "SUI0171",
                Severity::Error,
                m.offset,
                format!("socket `{sock}` is connected by the event `{ev}`, but no state handles it in `on`"),
                format!("add `{ev}: \"<state>\"` to `on` of the state that shows `{sock}`"),
                vec![],
            ),
            Some(_) => {}
        }
        match spec.retry_max {
            None => emit(
                "SUI0172",
                Severity::Error,
                m.offset,
                format!("socket `{sock}` does not say how often it reconnects"),
                "add `retry: { max: 3 }` (0 for never); reconnection must be bounded so a dead server ends in `failed`".into(),
                vec![],
            ),
            Some(n) if !(0.0..=10.0).contains(&n) || n.fract() != 0.0 => emit(
                "SUI0172",
                Severity::Error,
                m.offset,
                format!("socket `{sock}` has retry.max {n}, which is not an integer in 0..=10"),
                "use a small integer, or 0 for none".into(),
                vec![],
            ),
            Some(_) => {}
        }
    }
    // SUI0135 / SUI0136 / SUI0137: the protocol of a resource (SUI-SPEC-M-RESOURCE-PROTOCOL).
    for (res, spec) in &m.resources {
        let reads = |s: &crate::model::State| {
            let mut a = BTreeSet::new();
            collect_when_keys(&s.view, &mut a);
            a.iter().any(|x| {
                matches!(crate::model::Atom::parse(x), crate::model::Atom::Equals(k, _) if &k == res)
            })
        };
        match &spec.load {
            None => emit(
                "SUI0135",
                Severity::Error,
                m.offset,
                format!("resource `{res}` declares no `load` event, so nothing ever starts its request and it stays idle"),
                format!("write resource({{ load: \"load-{res}\" }}) and handle that event in `on` of the state that shows it"),
                vec![],
            ),
            Some(ev) if !m.states.values().any(|s| s.on.contains_key(ev)) => emit(
                "SUI0135",
                Severity::Error,
                m.offset,
                format!("resource `{res}` is started by the event `{ev}`, but no state handles it in `on`"),
                format!("add `{ev}: \"<state>\"` to `on` of the state that shows `{res}`"),
                vec![],
            ),
            Some(_) => {}
        }
        if let Some(n) = spec.retry_max {
            if !(0.0..=10.0).contains(&n) || n.fract() != 0.0 {
                emit(
                    "SUI0137",
                    Severity::Error,
                    m.offset,
                    format!(
                        "resource `{res}` has retry.max {n}, which is not an integer in 0..=10"
                    ),
                    "retries must be bounded: use a small integer, or 0 for none".into(),
                    vec![],
                );
            }
        }
        // SUI0145 / SUI0146: the request contract is complete and its statuses make sense (SUI-SPEC-M-MSW)
        match (&spec.request, spec.responses.is_empty()) {
            (None, false) => emit(
                "SUI0145",
                Severity::Error,
                m.offset,
                format!("resource `{res}` lists `responses` but no `request`"),
                format!("add request: {{ method: \"GET\", path: \"/api/{res}\" }}"),
                vec![],
            ),
            (Some((method, path)), _) => {
                if !matches!(method.as_str(), "GET" | "POST" | "PUT" | "PATCH" | "DELETE")
                    || !path.starts_with('/')
                {
                    emit(
                        "SUI0145",
                        Severity::Error,
                        m.offset,
                        format!("resource `{res}`: request `{method} {path}` needs a method (GET, POST, PUT, PATCH, DELETE) and a path starting with `/`"),
                        "write request: { method: \"GET\", path: \"/api/items\" }".into(),
                        vec![],
                    );
                }
                for outcome in spec.states() {
                    if matches!(outcome.as_str(), "idle" | "loading" | "timeout") {
                        continue; // no answer: not started, in flight, never arrives
                    }
                    match spec.responses.get(&outcome) {
                        None => emit(
                            "SUI0145",
                            Severity::Error,
                            m.offset,
                            format!("resource `{res}` declares a request but no response for the outcome `{outcome}`"),
                            format!("add responses: {{ \"{outcome}\": {{ status: {}, body: ... }} }}", if outcome.starts_with("error") { 500 } else { 200 }),
                            vec![],
                        ),
                        Some((status, _)) => {
                            let good = if outcome.starts_with("error") { (400..=599).contains(status) } else { (200..=299).contains(status) };
                            if !good {
                                emit(
                                    "SUI0146",
                                    Severity::Error,
                                    m.offset,
                                    format!("resource `{res}`: the outcome `{outcome}` answers with status {status}, which does not fit it"),
                                    "ok and empty answer 2xx; failures answer 4xx or 5xx".into(),
                                    vec![],
                                );
                            }
                        }
                    }
                }
                for outcome in spec.responses.keys() {
                    if !spec.states().contains(outcome) {
                        emit(
                            "SUI0145",
                            Severity::Error,
                            m.offset,
                            format!("resource `{res}` has a response for `{outcome}`, which is not one of its outcomes"),
                            format!("outcomes: {}", spec.states().join(", ")),
                            vec![],
                        );
                    }
                }
            }
            (None, true) => {}
        }
        // SUI0139: a button that starts the request is shown while it is already in flight
        if let Some(ev) = &spec.load {
            for (name, s) in &m.states {
                if retry_button(&s.view, ev, res, "loading", false) {
                    match spec.concurrency.as_deref() {
                        None => emit(
                            "SUI0139",
                            Severity::Error,
                            s.view.offset,
                            format!("state `{name}` offers `{ev}` while `{res}` is loading, so a second request can start while one is in flight, and nothing says what happens to the two answers"),
                            "declare resource({ concurrency: \"latest\" }) (the newest answer wins, older ones are dropped), \"cancel\", or \"queue\"; or stop showing the button while loading".into(),
                            vec![format!("state: {name}"), format!("{res}: loading")],
                        ),
                        Some("ignore") => emit(
                            "SUI0139",
                            Severity::Error,
                            s.view.offset,
                            format!("state `{name}` offers `{ev}` while `{res}` is loading, but the policy `ignore` drops it: the button does nothing"),
                            "hide the button while loading (show it only for ok, empty, error and timeout), or choose latest, cancel or queue".into(),
                            vec![format!("state: {name}"), format!("{res}: loading")],
                        ),
                        Some(_) => {}
                    }
                }
            }
        }
        for (need, ev) in spec.recoveries() {
            let (need, ev) = (need.as_str(), ev.unwrap_or_default());
            let ev = &ev;
            if ev.is_empty() {
                continue; // reported above: no `load` event
            }
            if !m.states.values().any(|s| s.on.contains_key(ev)) && spec.load.as_ref() != Some(ev) {
                emit(
                    "SUI0135",
                    Severity::Error,
                    m.offset,
                    format!(
                        "the recovery event `{ev}` of `{res}` ({need}) is not handled by any state"
                    ),
                    format!("add `{ev}: \"<state>\"` to `on` of the state that shows `{res}`"),
                    vec![],
                );
            }
            {
                for (name, s) in &m.states {
                    if !reads(s) {
                        continue;
                    }
                    if !retry_button(&s.view, ev, res, need, false) {
                        emit(
                            "SUI0136",
                            Severity::Error,
                            s.view.offset,
                            format!("state `{name}` shows `{res}` as `{need}` but offers no way to retry: no button sends `{ev}` there"),
                            format!("add button({{ id: \"retry-{need}\", label: \"Retry\", onPress: \"{ev}\", when: {{ key: \"{res}\", is: \"equals\", value: \"{need}\" }} }})"),
                            vec![format!("state: {name}"), format!("{res}: {need}")],
                        );
                    }
                }
            }
        }
    }
    // SUI0122: a progress bar needs max > 0 and either a literal 0 <= value <= max or a bound int within 0..max.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        for n in all.into_iter().filter(|n| n.kind == Kind::Progress) {
            let mx = n.max.unwrap_or(0.0);
            if let Some(key) = &n.bind {
                let ok = n
                    .value
                    .is_none()
                    .then(|| m.ints.get(key))
                    .flatten()
                    .is_some_and(|i| i.min >= 0.0 && i.max <= mx);
                if mx <= 0.0 || !ok {
                    emit(
                        "SUI0122",
                        Severity::Error,
                        n.offset,
                        format!("progress `{}` binds `{key}` with max {mx} in state `{name}`, but `{key}` is not an int within 0..max (or `value` is also set)", n.id),
                        "bind an int declared in `context` whose min >= 0 and max <= the progress max, without a literal value".into(),
                        vec![],
                    );
                }
                continue;
            }
            let Some(v) = n.value else {
                emit(
                    "SUI0122",
                    Severity::Error,
                    n.offset,
                    format!(
                        "progress `{}` has neither `value` nor `bind` in state `{name}`",
                        n.id
                    ),
                    "give a literal value or bind an int".into(),
                    vec![],
                );
                continue;
            };
            if mx <= 0.0 || v < 0.0 || v > mx {
                emit(
                    "SUI0122",
                    Severity::Error,
                    n.offset,
                    format!(
                        "progress `{}` has value {v} and max {mx} in state `{name}`",
                        n.id
                    ),
                    "use max > 0 and 0 <= value <= max".into(),
                    vec![],
                );
            }
        }
    }
    // SUI0110 (when keys) / SUI0116: conditions must use declared context keys, and few of them.
    for (name, s) in &m.states {
        let mut all = Vec::new();
        collect_all(&s.view, &mut all);
        let mut keys = BTreeSet::new();
        for n in all {
            if let Some(expr) = &n.when {
                let mut atoms = BTreeSet::new();
                expr.atoms(&mut atoms);
                keys.extend(atoms.iter().cloned());
                for key in atoms.iter().flat_map(|a| {
                    crate::model::Atom::parse(a)
                        .keys()
                        .into_iter()
                        .map(String::from)
                        .collect::<Vec<_>>()
                }) {
                    let key = &key;
                    if !m.context.contains_key(key) && !m.ints.contains_key(key) {
                        emit(
                            "SUI0110",
                            Severity::Error,
                            n.offset,
                            format!("`when` of {} `{}` uses `{key}`, which machine `{}` does not declare in `context` (state `{name}`)", kind_name(&n.kind), n.id, m.id),
                            format!("add `{key}: \"\"` to the machine's `context`, or use one of: {}", m.context.keys().cloned().collect::<Vec<_>>().join(", ")),
                            vec![],
                        );
                    }
                }
            }
        }
        let coverage = when_coverage(&s.view, &m.context, &m.ints, &m.choices, &s.invariants);
        if let Coverage::TooMany(_) = coverage {
            emit(
                "SUI0116",
                Severity::Error,
                s.view.offset,
                format!("state `{name}` has {} distinct `when` conditions; at most {MAX_SAMPLED_WHEN_KEYS} are supported", keys.len()),
                "split the view into more states, or reduce the number of conditional keys".into(),
                vec![],
            );
        } else if let Coverage::Sampled(_) = coverage {
            emit(
                "SUI0116",
                Severity::NeedsReview,
                s.view.offset,
                format!("state `{name}` has {} distinct `when` conditions; all combinations are checked only up to {MAX_WHEN_KEYS}, so {} sampled variants were checked (all off, all on, and each condition flipped alone)", keys.len(), 2 + 2 * keys.len()),
                "if the conditions can change each other's layout, split the view into more states; otherwise a human can accept this".into(),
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
    for (base_name, s) in &m.states {
        let Some(repro) = reach.get(base_name) else {
            continue;
        };
        for (_, suffix, vview, _) in
            view_variants(&s.view, &m.context, &m.ints, &m.choices, &s.invariants)
        {
            let name = &format!("{base_name}{suffix}");
            let mut flow = Vec::new();
            layout_flow(&vview, 0.0, 0.0, (vw, vh), &mut flow);
            // SUI0118: base content wider than the viewport (SUI-SPEC-M-OVERFLOW).
            if let Some((id, _, r)) = flow.iter().find(|(_, _, r)| r.x + r.w > vw) {
                let leaves: Vec<String> = flow
                    .iter()
                    .filter(|(_, k, r)| {
                        matches!(
                            k,
                            Kind::Button
                                | Kind::Input
                                | Kind::Toggle
                                | Kind::Select
                                | Kind::Progress
                                | Kind::Text
                        ) && r.x + r.w > vw
                    })
                    .take(5)
                    .map(|(i, _, r)| format!("{i} (right edge {})", r.x + r.w))
                    .collect();
                emit(
                    "SUI0118",
                    Severity::Error,
                    s.view.offset,
                    format!(
                        "`{id}` is {}px wide from x={} and overflows the {vw}px viewport by {}px in state `{name}`; overflowing: {}",
                        r.w,
                        r.x,
                        r.x + r.w - vw,
                        leaves.join(", ")
                    ),
                    "shorten text/`cols`, drop a column, or split the row into a stack of rows".into(),
                    repro.clone(),
                );
            }
            let mut layers = Vec::new();
            collect_layers(&vview, &mut layers);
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
                if let Some(a) = &l.anchor {
                    if !flow.iter().any(|(id, _, _)| id == a) {
                        emit(
                            "SUI0120",
                            Severity::Error,
                            l.offset,
                            format!("layer `{}` is anchored to `{a}`, which is not in the base view of state `{name}`", l.id),
                            "anchor to the id of a stack/row/text/button/input in the same state's view (not inside a layer)".into(),
                            repro.clone(),
                        );
                        continue;
                    }
                }
                let Some(rect) = place(l, vw, vh, &flow) else {
                    emit(
                        "SUI0105",
                        Severity::NeedsReview,
                        l.offset,
                        format!("unknown place `{}` for layer `{}`", l.place, l.id),
                        "use one of: top-start, top-end, bottom-start, bottom-end, center (or anchor + side bottom-start|bottom-end|top-start|top-end)".into(),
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
                // SUI0108: explicit size smaller than the content.
                let (cw, ch) = layer_content(l);
                if cw > rect.w || ch > rect.h {
                    emit(
                    "SUI0108",
                    Severity::Error,
                    l.offset,
                    format!(
                        "layer `{}` content needs {cw}x{ch} but the layer is {}x{} in state `{name}`",
                        l.id, rect.w, rect.h
                    ),
                    "omit width/height to size the layer to its content, or enlarge it".into(),
                    repro.clone(),
                );
                }
                // SUI0117: a later layer drawn over this one (SUI-SPEC-M-LAYER-OVERLAP).
                for upper in layers_after(&vview, &l.id) {
                    let Some(ur) = place(upper, vw, vh, &flow) else {
                        continue;
                    };
                    let on_purpose = covers(upper).is_none_or(|a| a.contains(&l.id));
                    if rect.overlaps(&ur) && !on_purpose {
                        emit(
                            "SUI0117",
                            Severity::Error,
                            upper.offset,
                            format!(
                                "layer `{}` covers layer `{}` in state `{name}`",
                                upper.id, l.id
                            ),
                            format!("give the layers different `place`s, show one at a time, or add \"{}\" to the upper layer's mayCover (or use scrim: true) if covering is intended", l.id),
                            repro.clone(),
                        );
                    }
                }
                // SUI0100: occlusion of base-view leaves (button, input, text).
                if let Some(allowed) = covers(l) {
                    for (id, kind, r) in &flow {
                        let leaf = matches!(
                            kind,
                            Kind::Button
                                | Kind::Input
                                | Kind::Toggle
                                | Kind::Select
                                | Kind::Progress
                                | Kind::Text
                        );
                        if leaf && rect.overlaps(r) && !allowed.contains(id) {
                            emit(
                            "SUI0100",
                            Severity::Error,
                            l.offset,
                            format!(
                                "layer `{}` covers {} `{id}` in state `{name}`",
                                l.id,
                                kind_name(kind)
                            ),
                            format!("move or shrink the layer, or add \"{id}\" to its mayCover (or use mayCover: \"all\" / scrim: true for a modal) if covering is intended"),
                            repro.clone(),
                        );
                        }
                    }
                }
            }
        }
    }
    out.extend(check_contrast(file, source, rules, m));
    out
}

/// Predicted rectangles for every node of one state (SUI-SPEC-ORACLE).
#[derive(Debug, Clone, PartialEq)]
pub struct StateLayout {
    pub machine: String,
    pub state: String,
    pub nodes: Vec<(String, Rect)>,
    /// child id -> parent id (the containing stack, row or layer).
    pub parents: BTreeMap<String, String>,
    /// Condition assignment of this variant (key -> non-empty), empty when the state has no `when`.
    pub when: BTreeMap<String, bool>,
    /// A concrete context that realises `when` (empty when the state has no conditions).
    pub context: BTreeMap<String, String>,
}

fn collect_parents(n: &Node, out: &mut BTreeMap<String, String>) {
    for c in &n.children {
        out.insert(c.id.clone(), n.id.clone());
        collect_parents(c, out);
    }
}

/// Flow nodes plus placed layers and their children, per state, in sorted state order.
pub fn layouts(m: &Machine, rules: &Rules) -> Vec<StateLayout> {
    let (vw, vh) = (
        f64::from(rules.viewport.width),
        f64::from(rules.viewport.height),
    );
    m.states
        .iter()
        .flat_map(|(name, s)| {
            view_variants(&s.view, &m.context, &m.ints, &m.choices, &s.invariants)
                .into_iter()
                .map(move |(assignment, suffix, view, context)| {
                    let mut flow = Vec::new();
                    layout_flow(&view, 0.0, 0.0, (vw, vh), &mut flow);
                    let flow_ref = flow.clone();
                    let mut nodes: Vec<(String, Rect)> =
                        flow.into_iter().map(|(id, _, r)| (id, r)).collect();
                    let mut layers = Vec::new();
                    collect_layers(&view, &mut layers);
                    for l in layers {
                        if let Some(r) = place(l, vw, vh, &flow_ref) {
                            nodes.push((l.id.clone(), r));
                            let mut inner = Vec::new();
                            layout_layer_children(l, &r, &mut inner);
                            nodes.extend(inner.into_iter().map(|(id, _, r)| (id, r)));
                        }
                    }
                    let mut parents = BTreeMap::new();
                    collect_parents(&view, &mut parents);
                    StateLayout {
                        machine: m.id.clone(),
                        state: format!("{name}{suffix}"),
                        nodes,
                        parents,
                        when: assignment,
                        context,
                    }
                })
        })
        .collect()
}

/// Maximum distinct `when` conditions of one state (2^N variants).
pub const MAX_WHEN_KEYS: usize = 4;
/// Up to this many conditions are checked by sampling (SUI-SPEC-M-WHEN-SAMPLED); more is an error.
pub const MAX_SAMPLED_WHEN_KEYS: usize = 16;

/// Is there a button sending `event` that is shown only when `res` equals `value` (itself or an ancestor)?
fn retry_button(n: &Node, event: &str, res: &str, value: &str, inherited: bool) -> bool {
    let mut a = BTreeSet::new();
    if let Some(e) = &n.when {
        e.atoms(&mut a);
    }
    let here = inherited
        || a.iter().any(|x| {
            matches!(crate::model::Atom::parse(x), crate::model::Atom::Equals(k, v) if k == res && v == value)
        });
    (n.kind == Kind::Button && n.on_press == event && here)
        || n.children
            .iter()
            .any(|c| retry_button(c, event, res, value, here))
}

/// Every atom the `when` conditions of a view read.
pub(crate) fn collect_when_atoms(n: &Node, out: &mut BTreeSet<String>) {
    collect_when_keys(n, out)
}

/// Ids of the nodes shown under an assignment of the `when` atoms.
pub(crate) fn visible_node_ids(
    n: &Node,
    assign: &BTreeMap<String, bool>,
    out: &mut BTreeSet<String>,
) {
    if let Some(f) = filter_when(n, assign) {
        let mut all = Vec::new();
        collect_all(&f, &mut all);
        out.extend(all.iter().map(|x| x.id.clone()));
    }
}

fn collect_when_keys(n: &Node, out: &mut BTreeSet<String>) {
    if let Some(e) = &n.when {
        e.atoms(out);
    }
    for c in &n.children {
        collect_when_keys(c, out);
    }
}

/// Copy of `n` with nodes whose condition is false under `assign` removed.
fn filter_when(n: &Node, assign: &BTreeMap<String, bool>) -> Option<Node> {
    if let Some(e) = &n.when {
        if !e.eval(assign) {
            return None;
        }
    }
    let mut out = n.clone();
    out.children = n
        .children
        .iter()
        .filter_map(|c| filter_when(c, assign))
        .collect();
    Some(out)
}

/// `(assignment, label suffix, view, witness context)` of one `when` variant.
pub type Variant = (
    BTreeMap<String, bool>,
    String,
    Node,
    BTreeMap<String, String>,
);

/// A context realising `assign` (every atom evaluates to its assigned value), searched over a
/// small deterministic candidate set per key; `None` when the combination is impossible
/// (e.g. `pw` is empty but not shorter than 8).
/// Candidate values of context key `k` for rendering/enumerating: ints (the whole range when small,
/// else boundary values), choices (their options), strings (lengths and compared values).
fn cands_for(
    k: &str,
    atoms: &[crate::model::Atom],
    initial: &BTreeMap<String, String>,
    ints: &BTreeMap<String, crate::model::IntSpec>,
    choices: &BTreeMap<String, crate::model::ChoiceSpec>,
    inv: &BTreeMap<String, crate::model::Inv>,
) -> Vec<String> {
    use crate::model::{Atom, Inv};
    // does the state's invariant allow this value of this key?
    let allowed = |k: &str, v: &str| match inv.get(k) {
        Some(Inv::Range(lo, hi)) => v.parse::<f64>().is_ok_and(|x| x >= *lo && x <= *hi),
        Some(Inv::OneOf(opts)) => opts.iter().any(|o| o == v),
        None => true,
    };
    if let Some(spec) = ints.get(k) {
        // ints: every value of a small range, else the interesting boundary values
        let (lo, hi) = (spec.min as i64, spec.max as i64);
        let mut vals: Vec<i64> = if hi - lo < 64 {
            (lo..=hi).collect()
        } else {
            let mut v = vec![lo, spec.initial as i64, hi];
            for a in atoms {
                if let Atom::AtLeast(ak, n) = a {
                    if ak == k {
                        v.extend([*n as i64 - 1, *n as i64]);
                    }
                }
                // compared with another int: its boundary values and their neighbours
                if let Atom::Gt(a1, a2) = a {
                    let other = if a1 == k {
                        a2
                    } else if a2 == k {
                        a1
                    } else {
                        continue;
                    };
                    if let Some(o) = ints.get(other) {
                        for b in [o.min, o.initial, o.max] {
                            v.extend([b as i64 - 1, b as i64, b as i64 + 1]);
                        }
                    }
                }
            }
            v.retain(|x| (lo..=hi).contains(x));
            v
        };
        // start from the initial value so unconditioned keys keep it
        if let Some(p) = vals.iter().position(|v| *v == spec.initial as i64) {
            let first = vals.remove(p);
            vals.insert(0, first);
        }
        let mut seen = BTreeSet::new();
        vals.retain(|v| seen.insert(*v));
        return vals
            .iter()
            .map(|v| v.to_string())
            .filter(|v| allowed(k, v))
            .collect();
    }
    if let Some(ch) = choices.get(k) {
        // enums: only their options are possible values, the initial one first
        let mut v = vec![ch.initial.clone()];
        v.extend(ch.options.iter().cloned());
        let mut seen = BTreeSet::new();
        v.retain(|x| seen.insert(x.clone()));
        return v.into_iter().filter(|x| allowed(k, x)).collect();
    }
    let mut c = vec![String::new()];
    if let Some(v) = initial.get(k).filter(|v| !v.is_empty()) {
        c.push(v.clone());
    }
    c.push("x".into());
    for a in atoms {
        // every key gets every mentioned length so `differs`/`same` can be equal at length n
        if let Atom::Shorter(_, n) = a {
            c.push("x".repeat(n.saturating_sub(1)));
            c.push("x".repeat(*n));
        }
        // every key gets the values it is compared with, so `equals` can hold
        if let Atom::Equals(_, v) = a {
            c.push(v.clone());
        }
    }
    c.push("y".into());
    let mut seen = BTreeSet::new();
    c.retain(|v| seen.insert(v.clone()));
    c
}

/// Groups of atom indices that share context keys (they must be solved together).
fn atom_groups(atoms: &[crate::model::Atom]) -> Vec<Vec<usize>> {
    let n = atoms.len();
    let mut group: Vec<usize> = (0..n).collect();
    fn find(g: &[usize], mut i: usize) -> usize {
        while g[i] != i {
            i = g[i];
        }
        i
    }
    // atoms that read a common key are joined through the first atom that read it: linear in the atoms
    // (comparing every pair made the whole check cubic in the number of conditions)
    let mut first_with: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, a) in atoms.iter().enumerate() {
        for k in a.keys() {
            match first_with.get(k) {
                Some(&j) => {
                    let (ri, rj) = (find(&group, i), find(&group, j));
                    if ri != rj {
                        group[rj] = ri;
                    }
                }
                None => {
                    first_with.insert(k, i);
                }
            }
        }
    }
    let roots: BTreeSet<usize> = (0..n).map(|i| find(&group, i)).collect();
    roots
        .into_iter()
        .map(|r| (0..n).filter(|i| find(&group, *i) == r).collect())
        .collect()
}

/// A context realising `assign`, solved group by group so independent conditions do not multiply.
fn witness(
    assign: &BTreeMap<String, bool>,
    initial: &BTreeMap<String, String>,
    ints: &BTreeMap<String, crate::model::IntSpec>,
    choices: &BTreeMap<String, crate::model::ChoiceSpec>,
    inv: &BTreeMap<String, crate::model::Inv>,
) -> Option<BTreeMap<String, String>> {
    use crate::model::Atom;
    let atoms: Vec<(Atom, bool)> = assign.iter().map(|(a, v)| (Atom::parse(a), *v)).collect();
    let plain: Vec<Atom> = atoms.iter().map(|(a, _)| a.clone()).collect();
    let mut ctx = BTreeMap::new();
    for g in atom_groups(&plain) {
        let part: Vec<(Atom, bool)> = g.iter().map(|i| atoms[*i].clone()).collect();
        ctx.extend(witness_group(&part, initial, ints, choices, inv)?);
    }
    Some(ctx)
}

fn witness_group(
    atoms: &[(crate::model::Atom, bool)],
    initial: &BTreeMap<String, String>,
    ints: &BTreeMap<String, crate::model::IntSpec>,
    choices: &BTreeMap<String, crate::model::ChoiceSpec>,
    inv: &BTreeMap<String, crate::model::Inv>,
) -> Option<BTreeMap<String, String>> {
    use crate::model::Atom;
    let mut keys: BTreeSet<String> = BTreeSet::new();
    for (a, _) in atoms {
        keys.extend(a.keys().into_iter().map(String::from));
    }
    let keys: Vec<String> = keys.into_iter().collect();
    let atom_list: Vec<Atom> = atoms.iter().map(|(a, _)| a.clone()).collect();
    let cands: Vec<Vec<String>> = keys
        .iter()
        .map(|k| cands_for(k, &atom_list, initial, ints, choices, inv))
        .collect();
    if cands.iter().any(Vec::is_empty) {
        // the state invariant leaves a key no value at all: this combination cannot occur
        return None;
    }
    // one int read only by `>= n` conditions (a list's length, a counter): the first candidate inside the interval the
    // conditions allow, found directly instead of trying every candidate against every condition
    if let [only] = keys.as_slice() {
        if ints.contains_key(only)
            && atoms
                .iter()
                .all(|(a, _)| matches!(a, Atom::AtLeast(k, _) if k == only))
        {
            let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
            for (a, v) in atoms {
                if let Atom::AtLeast(_, n) = a {
                    if *v {
                        lo = lo.max(*n);
                    } else {
                        hi = hi.min(*n - 1.0);
                    }
                }
            }
            return cands[0]
                .iter()
                .find(|c| c.parse::<f64>().is_ok_and(|x| x >= lo && x <= hi))
                .map(|c| BTreeMap::from([(only.clone(), c.clone())]));
        }
    }
    let mut idx = vec![0usize; keys.len()];
    for _ in 0..200_000 {
        let ctx: BTreeMap<String, String> = keys
            .iter()
            .zip(&idx)
            .enumerate()
            .map(|(i, (k, j))| (k.clone(), cands[i][*j].clone()))
            .collect();
        if atoms.iter().all(|(a, v)| a.holds(&ctx) == *v) {
            return Some(ctx);
        }
        // odometer, last key fastest
        let mut i = keys.len();
        loop {
            if i == 0 {
                return None;
            }
            i -= 1;
            idx[i] += 1;
            if idx[i] < cands[i].len() {
                break;
            }
            idx[i] = 0;
        }
    }
    None
}

/// Cap on the contexts enumerated per group of related conditions, and on the variants built from them.
const MAX_VALUE_CONTEXTS: usize = 20_000;
const MAX_VALUE_VARIANTS: usize = 4_096;

/// Every realisable truth assignment of the view's `when` atoms, found from the values the context
/// keys can take instead of from 2^N combinations (SUI-SPEC-M-WHEN-BY-VALUE). Atoms that read no
/// common key are independent groups; within a group the assignments are the distinct ones produced by
/// the candidate values (so 21 conditions `picked == n` give 22 assignments, not 2^21). `None` when a
/// group is too large to enumerate or the product of the groups exceeds the variant cap.
fn value_assignments(
    atoms: &BTreeSet<String>,
    initial: &BTreeMap<String, String>,
    ints: &BTreeMap<String, crate::model::IntSpec>,
    choices: &BTreeMap<String, crate::model::ChoiceSpec>,
    inv: &BTreeMap<String, crate::model::Inv>,
) -> Option<Vec<BTreeMap<String, bool>>> {
    use crate::model::Atom;
    let parsed: Vec<(String, Atom)> = atoms.iter().map(|a| (a.clone(), Atom::parse(a))).collect();
    // union-find over atoms by shared context keys
    let n = parsed.len();
    let mut group: Vec<usize> = (0..n).collect();
    fn find(g: &[usize], mut i: usize) -> usize {
        while g[i] != i {
            i = g[i];
        }
        i
    }
    for i in 0..n {
        for j in (i + 1)..n {
            let (ki, kj) = (parsed[i].1.keys(), parsed[j].1.keys());
            if ki.iter().any(|k| kj.contains(k)) {
                let (ri, rj) = (find(&group, i), find(&group, j));
                group[rj] = ri;
            }
        }
    }
    let roots: BTreeSet<usize> = (0..n).map(|i| find(&group, i)).collect();
    let mut per_group: Vec<Vec<BTreeMap<String, bool>>> = Vec::new();
    for root in roots {
        let members: Vec<&(String, Atom)> = (0..n)
            .filter(|i| find(&group, *i) == root)
            .map(|i| &parsed[i])
            .collect();
        let atom_list: Vec<Atom> = members.iter().map(|m| m.1.clone()).collect();
        let mut keys: BTreeSet<String> = BTreeSet::new();
        for a in &atom_list {
            keys.extend(a.keys().into_iter().map(String::from));
        }
        let keys: Vec<String> = keys.into_iter().collect();
        let cands: Vec<Vec<String>> = keys
            .iter()
            .map(|k| cands_for(k, &atom_list, initial, ints, choices, inv))
            .collect();
        if cands.iter().any(Vec::is_empty) {
            return None;
        }
        let total = cands
            .iter()
            .try_fold(1usize, |a, c| a.checked_mul(c.len()))
            .unwrap_or(usize::MAX);
        if total > MAX_VALUE_CONTEXTS {
            return None;
        }
        let mut seen: BTreeSet<Vec<bool>> = BTreeSet::new();
        let mut idx = vec![0usize; keys.len()];
        'all: loop {
            let ctx: BTreeMap<String, String> = keys
                .iter()
                .zip(&idx)
                .enumerate()
                .map(|(i, (k, j))| (k.clone(), cands[i][*j].clone()))
                .collect();
            seen.insert(atom_list.iter().map(|a| a.holds(&ctx)).collect());
            let mut i = keys.len();
            loop {
                if i == 0 {
                    break 'all;
                }
                i -= 1;
                idx[i] += 1;
                if idx[i] < cands[i].len() {
                    break;
                }
                idx[i] = 0;
            }
        }
        per_group.push(
            seen.into_iter()
                .map(|bits| {
                    members
                        .iter()
                        .zip(bits)
                        .map(|(m, b)| (m.0.clone(), b))
                        .collect()
                })
                .collect(),
        );
    }
    let total = per_group
        .iter()
        .try_fold(1usize, |a, g| a.checked_mul(g.len().max(1)))
        .unwrap_or(usize::MAX);
    if total > MAX_VALUE_VARIANTS {
        return None;
    }
    // product of the groups
    let mut out: Vec<BTreeMap<String, bool>> = vec![BTreeMap::new()];
    for g in per_group {
        let mut next = Vec::with_capacity(out.len() * g.len());
        for base in &out {
            for add in &g {
                let mut m = base.clone();
                m.extend(add.clone());
                next.push(m);
            }
        }
        out = next;
    }
    Some(out)
}

/// How the checker covers the `when` conditions of a view: exhaustively (by value or by 2^N), by
/// sampling, or not at all (too many conditions).
#[derive(Debug, PartialEq, Eq)]
pub enum Coverage {
    Exhaustive,
    Sampled(usize),
    TooMany(usize),
}

pub fn when_coverage(
    view: &Node,
    initial: &BTreeMap<String, String>,
    ints: &BTreeMap<String, crate::model::IntSpec>,
    choices: &BTreeMap<String, crate::model::ChoiceSpec>,
    inv: &BTreeMap<String, crate::model::Inv>,
) -> Coverage {
    let mut atoms = BTreeSet::new();
    collect_when_keys(view, &mut atoms);
    if atoms.len() <= MAX_WHEN_KEYS
        || value_assignments(&atoms, initial, ints, choices, inv).is_some()
    {
        Coverage::Exhaustive
    } else if atoms.len() <= MAX_SAMPLED_WHEN_KEYS {
        Coverage::Sampled(atoms.len())
    } else {
        Coverage::TooMany(atoms.len())
    }
}

/// One concrete view per realisable combination of the `when` conditions it uses
/// (SUI-SPEC-M-WHEN, SUI-SPEC-M-WHEN-VALUES). Each variant is `(assignment, label suffix, view,
/// witness context)`; a view without conditions has one variant.
pub fn view_variants(
    view: &Node,
    initial: &BTreeMap<String, String>,
    ints: &BTreeMap<String, crate::model::IntSpec>,
    choices: &BTreeMap<String, crate::model::ChoiceSpec>,
    inv: &BTreeMap<String, crate::model::Inv>,
) -> Vec<Variant> {
    let mut all_atoms = BTreeSet::new();
    collect_when_keys(view, &mut all_atoms);
    let by_value = if all_atoms.len() > MAX_WHEN_KEYS {
        value_assignments(&all_atoms, initial, ints, choices, inv)
    } else {
        None
    };
    let keys: Vec<String> = if by_value.is_some() {
        all_atoms.iter().cloned().collect()
    } else {
        all_atoms
            .iter()
            .take(MAX_SAMPLED_WHEN_KEYS)
            .cloned()
            .collect()
    };
    let assignments: Vec<BTreeMap<String, bool>> = if let Some(v) = by_value {
        v
    } else if keys.len() <= MAX_WHEN_KEYS {
        // exhaustive: every combination
        (0..(1u32 << keys.len()))
            .map(|bits| {
                keys.iter()
                    .enumerate()
                    .map(|(i, k)| (k.clone(), bits & (1 << i) != 0))
                    .collect()
            })
            .collect()
    } else {
        // sampled: all off, all on, and each condition flipped alone (from either base)
        let all =
            |v: bool| -> BTreeMap<String, bool> { keys.iter().map(|k| (k.clone(), v)).collect() };
        let mut v = vec![all(false), all(true)];
        for k in &keys {
            for base in [false, true] {
                let mut a = all(base);
                a.insert(k.clone(), !base);
                v.push(a);
            }
        }
        v
    };
    let mut out = Vec::new();
    for assign in assignments {
        let Some(mut ctx) = (if keys.is_empty() {
            Some(BTreeMap::new())
        } else {
            witness(&assign, initial, ints, choices, inv)
        }) else {
            continue;
        };
        // the state guarantees these values even when no condition reads them
        for (k, i) in inv {
            ctx.entry(k.clone()).or_insert_with(|| match i {
                crate::model::Inv::Range(lo, _) => format!("{}", *lo as i64),
                crate::model::Inv::OneOf(o) => o.first().cloned().unwrap_or_default(),
            });
        }
        let label = if keys.is_empty() {
            String::new()
        } else {
            let parts: Vec<String> = keys
                .iter()
                .map(|k| format!("{k}={}", crate::model::Atom::parse(k).label(assign[k])))
                .collect();
            format!("[{}]", parts.join(","))
        };
        if let Some(v) = filter_when(view, &assign) {
            out.push((assign, label, v, ctx));
        }
    }
    out
}

/// Hex colour of a palette token, or why it cannot be resolved.
fn resolve_color(rules: &Rules, token: &str) -> Result<[u8; 3], String> {
    let hex = rules
        .colors
        .get(token)
        .ok_or_else(|| format!("palette colour `{token}` has no entry in rules.colors"))?;
    crate::contrast::parse_hex(hex)
        .ok_or_else(|| format!("rules.colors.{token} (`{hex}`) is not #rgb or #rrggbb"))
}

fn hex_of(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

struct ContrastCtx<'a> {
    file: &'a str,
    source: &'a str,
    rules: &'a Rules,
    state: &'a str,
    /// Colour of text that names none.
    text: String,
    out: Vec<Diagnostic>,
}

impl ContrastCtx<'_> {
    fn review(&mut self, n: &Node, why: String) {
        self.out.push(Diagnostic {
            code: "SUI0112".into(),
            severity: Severity::NeedsReview,
            message: format!(
                "contrast of {} `{}` could not be computed in state `{}`: {why}",
                kind_name(&n.kind),
                n.id,
                self.state
            ),
            location: locate(self.file, self.source, n.offset),
            expected: None,
            found: None,
            help: Some("define the colour as #rgb or #rrggbb in rules.yaml `colors`, or have a human review the contrast".into()),
            repro_path: vec![],
        });
    }

    fn measure(&mut self, n: &Node, fg: [u8; 3], bg: [u8; 3]) {
        let min = self.rules.min_contrast;
        let r = crate::contrast::ratio(fg, bg);
        // Compare on the displayed (2-decimal) value so 4.499 does not print as "4.50 < 4.5".
        if (r * 100.0).round() / 100.0 >= min {
            return;
        }
        let mut better: Vec<(String, f64)> = self
            .rules
            .palette
            .iter()
            .filter_map(|name| {
                let c = resolve_color(self.rules, name).ok()?;
                let cr = crate::contrast::ratio(c, bg);
                (cr >= min).then(|| (name.clone(), cr))
            })
            .collect();
        better.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let hint = if better.is_empty() {
            "no palette colour reaches the minimum on this background; change the background"
                .to_string()
        } else {
            let list: Vec<String> = better
                .iter()
                .take(3)
                .map(|(name, cr)| format!("{name} ({cr:.2}:1)"))
                .collect();
            format!(
                "use a colour that passes on this background, e.g. {}",
                list.join(", ")
            )
        };
        self.out.push(Diagnostic {
            code: "SUI0111".into(),
            severity: Severity::Error,
            message: format!(
                "{} `{}` has contrast {r:.2}:1 in state `{}`",
                kind_name(&n.kind),
                n.id,
                self.state
            ),
            location: locate(self.file, self.source, n.offset),
            expected: Some(format!(">= {min}:1")),
            found: Some(format!("{r:.2}:1 ({} on {})", hex_of(fg), hex_of(bg))),
            help: Some(hint),
            repro_path: vec![],
        });
    }

    fn token(&mut self, n: &Node, token: &Option<String>, default: &str) -> Option<[u8; 3]> {
        match token {
            None => crate::contrast::parse_hex(default),
            Some(t) => match resolve_color(self.rules, t) {
                Ok(c) => Some(c),
                Err(why) => {
                    self.review(n, why);
                    None
                }
            },
        }
    }

    /// `bg` is the inherited background; `None` means it was unresolvable (already reported).
    fn walk(&mut self, n: &Node, bg: Option<[u8; 3]>) {
        use crate::contrast::DEFAULT_BUTTON_BACKGROUND;
        let default_text = self.text.clone();
        match n.kind {
            Kind::Text => {
                let fg = self.token(n, &n.color, &default_text);
                if let (Some(fg), Some(bg)) = (fg, bg) {
                    self.measure(n, fg, bg);
                }
            }
            Kind::Button => {
                let fg = self.token(n, &n.color, &default_text);
                let own_bg = self.token(n, &n.background, DEFAULT_BUTTON_BACKGROUND);
                if let (Some(fg), Some(bg)) = (fg, own_bg) {
                    self.measure(n, fg, bg);
                }
            }
            Kind::Stack | Kind::Row | Kind::Layer => {
                let next = match &n.background {
                    None => bg,
                    Some(_) => self.token(n, &n.background, ""),
                };
                for c in &n.children {
                    self.walk(c, next);
                }
            }
            Kind::Input
            | Kind::Toggle
            | Kind::Select
            | Kind::Progress
            | Kind::Image
            | Kind::Island
            | Kind::Canvas
            | Kind::Shape
            | Kind::Icon => {}
        }
    }
}

/// SUI0111/SUI0112: WCAG contrast of text and button labels against their background.
/// Skipped when rules.colors is empty (no data to compute from).
pub fn check_contrast(file: &str, source: &str, rules: &Rules, m: &Machine) -> Vec<Diagnostic> {
    check_contrast_on(
        file,
        source,
        rules,
        m,
        crate::contrast::PAGE_BACKGROUND,
        crate::contrast::DEFAULT_TEXT,
    )
}

/// Contrast with a given page background and default text colour (a theme, SUI-SPEC-M-THEMES).
pub fn check_contrast_on(
    file: &str,
    source: &str,
    rules: &Rules,
    m: &Machine,
    page_hex: &str,
    text_hex: &str,
) -> Vec<Diagnostic> {
    if rules.colors.is_empty() {
        return vec![];
    }
    let page = crate::contrast::parse_hex(page_hex);
    let mut ctx = ContrastCtx {
        file,
        source,
        rules,
        state: "",
        text: text_hex.to_string(),
        out: vec![],
    };
    for (name, s) in &m.states {
        ctx.state = name;
        ctx.walk(&s.view, page);
    }
    ctx.out
}
