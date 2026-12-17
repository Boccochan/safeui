//! Scenarios: a deterministic script of what the user and the environment do, run against a machine
//! (SUI-SPEC-M-SCENARIO, ADR 0010). A scenario is data in the IR; the simulator applies the same
//! transition rules the run time applies (events, guards, `set`, derived keys, resource requests,
//! timeouts) and checks the expectations written in the script. Every step is deterministic: no clock,
//! no network, no randomness; time moves only by `tick`.

use crate::model::{Atom, Machine, WhenExpr};
use crate::stage::Session;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Expect {
    pub state: Option<String>,
    pub ctx: BTreeMap<String, String>,
    /// Node ids that must be shown / hidden in the current state under the current context.
    pub visible: Vec<String>,
    pub hidden: Vec<String>,
    /// The node that must hold focus / the text that must be on the clipboard (SUI-SPEC-M-COMMANDS).
    pub focus: Option<String>,
    pub copied: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The user presses a button (or the host sends the event).
    Press {
        event: String,
        arg: Option<String>,
    },
    /// The environment answers the request in flight: the resource becomes `outcome`; `with` sets
    /// context values that arrive with the answer (a list length, for instance).
    Respond {
        resource: String,
        outcome: String,
        with: BTreeMap<String, String>,
    },
    /// Time passes (milliseconds).
    Tick(f64),
    /// The app starts again with this in storage.
    Reload(Seed),
    /// The connection of a socket changes: `open` (connected), `drop` (lost), `close` (the server ended it).
    Socket {
        socket: String,
        outcome: String,
    },
    /// A message of `kind` arrives on a socket, carrying `with`.
    Message {
        socket: String,
        kind: String,
        with: Option<String>,
    },
    /// The user types into inputs or drags int keys to new values (clamped to the declared ranges).
    Input(BTreeMap<String, String>),
    /// The host reports the file the user picked: its media type and size in kilobytes.
    File {
        name: String,
        mime: String,
        kb: f64,
    },
    /// The user presses a keyboard shortcut (a chord such as `ctrl+z`).
    Key(String),
    /// The environment changes (the network drops, the role changes, a flag flips).
    Environment(BTreeMap<String, String>),
    Expect(Expect),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub steps: Vec<Step>,
}

/// One failed step: its index, a description of the steps so far, and what went wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub scenario: String,
    pub step: usize,
    pub trace: Vec<String>,
    pub message: String,
}

fn describe(s: &Step) -> String {
    match s {
        Step::Press { event, arg: None } => format!("press {event}"),
        Step::Press {
            event,
            arg: Some(a),
        } => format!("press {event} (arg {a})"),
        Step::Respond {
            resource, outcome, ..
        } => format!("{resource} answers {outcome}"),
        Step::Socket { socket, outcome } => format!("{socket} {outcome}"),
        Step::Message { socket, kind, .. } => format!("{socket} delivers {kind}"),
        Step::Tick(ms) => format!("{ms} ms pass"),
        Step::Key(k) => format!("key {k}"),
        Step::File { name, mime, kb } => format!("{name} picks a {mime} of {kb} kB"),
        Step::Input(_) => "input".into(),
        Step::Reload(_) => "the app restarts".into(),
        Step::Environment(_) => "environment changes".into(),
        Step::Expect(_) => "expect".into(),
    }
}

struct Sim<'a> {
    m: &'a Machine,
    session: Option<&'a Session>,
    state: String,
    ctx: BTreeMap<String, String>,
    elapsed: f64,
    /// What the storage port holds: (version, persisted values), as last written.
    stored: Option<(u32, BTreeMap<String, String>)>,
    /// The storage port refuses writes (quota exceeded).
    storage_full: bool,
    /// Reconnection attempts used since a socket last opened.
    attempts: BTreeMap<String, u32>,
    /// What the last commands asked of the host.
    focus: Option<String>,
    copied: Option<String>,
}

/// What the host's storage holds when the app starts again (SUI-SPEC-M-STORAGE).
#[derive(Debug, Clone, PartialEq)]
pub enum Seed {
    /// Whatever the app wrote last.
    Stored,
    Empty,
    /// Unparseable data.
    Corrupt,
    /// A full disk: reads work, every write fails.
    Full,
    /// A recorded snapshot of some version.
    Data(u32, BTreeMap<String, String>),
}

/// Why a message payload is outside its declared domain (`None` when it is inside).
fn payload_problem(p: Option<&crate::model::Payload>, v: Option<&str>) -> Option<String> {
    use crate::model::Payload;
    match (p, v) {
        (None, None) => None,
        (None, Some(_)) => Some("the message carries no payload".into()),
        (Some(_), None) => Some("the message needs a payload".into()),
        (Some(Payload::Int(lo, hi)), Some(s)) => match s.parse::<f64>() {
            Ok(n) if n.fract() == 0.0 && n >= *lo && n <= *hi => None,
            _ => Some(format!("`{s}` is not an integer in {lo}..{hi}")),
        },
        (Some(Payload::Choice(opts)), Some(s)) => (!opts.iter().any(|o| o == s))
            .then(|| format!("`{s}` is not one of: {}", opts.join(", "))),
        (Some(Payload::Text(max)), Some(s)) => {
            (s.chars().count() as f64 > *max).then(|| format!("longer than maxLen {max}"))
        }
    }
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl Sim<'_> {
    fn cond_holds(&self, c: &WhenExpr, arg: Option<&str>) -> bool {
        let mut ctx = self.ctx.clone();
        if let Some(a) = arg {
            ctx.insert("$arg".into(), a.to_string());
        }
        let mut names = BTreeSet::new();
        c.atoms(&mut names);
        let assign: BTreeMap<String, bool> = names
            .iter()
            .map(|n| (n.clone(), Atom::parse(n).holds(&ctx)))
            .collect();
        c.eval(&assign)
    }

    fn recompute_derived(&mut self) {
        let Some(session) = self.session else { return };
        for (key, d) in &self.m.derived {
            let parts: Vec<String> = d
                .from
                .iter()
                .map(|k| {
                    let v = self.ctx.get(k).cloned().unwrap_or_default();
                    if self.m.ints.contains_key(k) {
                        format!("{}:{}", json_str(k), v)
                    } else {
                        format!("{}:{}", json_str(k), json_str(&v))
                    }
                })
                .collect();
            if let Ok(o) = session.call(d.fn_id, &format!("[{{{}}}]", parts.join(","))) {
                if let Some((lo, hi)) = d.range {
                    // a derived int: an integer inside its declared range
                    if let Ok(n) = o.parse::<f64>() {
                        if n.fract() == 0.0 && n >= lo && n <= hi {
                            self.ctx.insert(key.clone(), format!("{n}"));
                        }
                    }
                } else {
                    let v = o.trim_matches('"').to_string();
                    if d.options.contains(&v) {
                        self.ctx.insert(key.clone(), v);
                    }
                }
            }
        }
    }

    /// Apply one `set` entry the way the run time does: out-of-range or invalid values are rejected.
    fn apply_set(&mut self, key: &str, op: &str, arg: Option<&str>) {
        if let Some(i) = self.m.ints.get(key) {
            let cur: f64 = self
                .ctx
                .get(key)
                .and_then(|v| v.parse().ok())
                .unwrap_or(i.initial);
            let next = if let Some(id) = crate::fn_check::fn_id(op) {
                let Some(session) = self.session else { return };
                let a = arg.map_or("null".to_string(), |a| {
                    if a.parse::<f64>().is_ok() {
                        a.to_string()
                    } else {
                        json_str(a)
                    }
                });
                match session.call(id, &format!("[{cur},{a}]")) {
                    Ok(o) => match o.parse::<f64>() {
                        Ok(v) if v.fract() == 0.0 && v >= i.min && v <= i.max => v,
                        _ => return,
                    },
                    Err(_) => return,
                }
            } else {
                let raw = match crate::model::parse_op(op) {
                    Some(crate::model::SetOp::Assign(n)) => n,
                    Some(crate::model::SetOp::Add(d)) => cur + d,
                    Some(crate::model::SetOp::FromArg) => {
                        match arg.and_then(|a| a.parse::<f64>().ok()) {
                            Some(n) => n,
                            None => return,
                        }
                    }
                    None => return,
                };
                raw.clamp(i.min, i.max)
            };
            self.ctx.insert(key.to_string(), format!("{next}"));
            return;
        }
        let value = if op == "$arg" {
            match arg {
                Some(a) => a.to_string(),
                None => return,
            }
        } else if let Some(l) = op.strip_prefix('=') {
            l.to_string()
        } else {
            return;
        };
        if let Some(c) = self.m.choices.get(key) {
            if !c.options.contains(&value) {
                return;
            }
        }
        if let Some(s) = self.m.strings.get(key) {
            if value.chars().count() as f64 > s.max_len {
                return;
            }
        }
        self.ctx.insert(key.to_string(), value);
    }

    /// Run a whole-store reducer on the context `before` and the argument, applying what it returns that it may write.
    fn run_update(
        &mut self,
        u: &crate::model::UpdateSpec,
        before: &BTreeMap<String, String>,
        arg: Option<&str>,
    ) {
        let Some(session) = self.session else { return };
        let parts: Vec<String> = u
            .reads
            .iter()
            .map(|k| {
                let v = before.get(k).cloned().unwrap_or_default();
                if self.m.ints.contains_key(k) {
                    format!("{}:{}", json_str(k), v)
                } else {
                    format!("{}:{}", json_str(k), json_str(&v))
                }
            })
            .collect();
        let a = arg.map_or("null".to_string(), |a| {
            if a.parse::<f64>().is_ok() {
                a.to_string()
            } else {
                json_str(a)
            }
        });
        if let Ok(o) = session.call(u.fn_id, &format!("[{{{}}},{a}]", parts.join(","))) {
            if let Ok(serde_json::Value::Object(patch)) =
                serde_json::from_str::<serde_json::Value>(&o)
            {
                if u.distinct {
                    let vals: Vec<&serde_json::Value> = patch.values().collect();
                    if vals.iter().enumerate().any(|(i, v)| vals[..i].contains(v)) {
                        return;
                    }
                }
                for (k, v) in patch {
                    if !u.writes.contains(&k) {
                        continue;
                    }
                    let text = match &v {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    self.apply_set(&k, &format!("={text}"), None);
                }
            }
        }
    }

    /// Fire `event` (a button, or `$after`) in the current state.
    fn fire(&mut self, event: &str, arg: Option<&str>) -> Result<(), String> {
        let s = &self.m.states[&self.state];
        let Some(default_to) = s.on.get(event).cloned().or_else(|| {
            (event == "$after")
                .then(|| s.after.as_ref().map(|(_, to)| to.clone()))
                .flatten()
        }) else {
            return Err(format!(
                "the event `{event}` is not handled in state `{}` (it would do nothing)",
                self.state
            ));
        };
        let before = self.ctx.clone();
        let cmds = s.commands.get(event).cloned().unwrap_or_default();
        let (to, set) = match s.guards.get(event) {
            Some(bs) => {
                let hit = bs
                    .iter()
                    .find(|b| b.cond.as_ref().is_none_or(|c| self.cond_holds(c, arg)))
                    .or(bs.last())
                    .cloned();
                match hit {
                    Some(b) => (b.to, b.set),
                    None => (default_to, BTreeMap::new()),
                }
            }
            None => (default_to, s.sets.get(event).cloned().unwrap_or_default()),
        };
        for (k, op) in &set {
            self.apply_set(k, op, arg);
        }
        // the whole-store reducer of the transition (SUI-SPEC-M-UPDATE): reads the context from before the transition
        let upd = match s.guards.get(event) {
            Some(bs) => bs
                .iter()
                .find(|b| b.cond.as_ref().is_none_or(|c| self.cond_holds(c, arg)))
                .or(bs.last())
                .and_then(|b| b.update.clone()),
            None => s.updates.get(event).cloned(),
        };
        if let Some(u) = upd {
            self.run_update(&u, &before, arg);
        }
        if to != self.state {
            self.elapsed = 0.0;
        }
        self.state = to;
        for c in cmds {
            match c {
                crate::model::Command::Copy(k) => {
                    self.copied = Some(self.ctx.get(&k).cloned().unwrap_or_default());
                }
                crate::model::Command::Focus(id) => {
                    self.recompute_derived();
                    if !self.visible_ids().contains(&id) {
                        return Err(format!(
                            "`{event}` focuses `{id}`, but it is hidden in state `{}` under this context",
                            self.state
                        ));
                    }
                    self.focus = Some(id);
                }
            }
        }
        // pressing the event that opens a socket starts connecting (a socket that is already up ignores it)
        for (sock, spec) in &self.m.sockets {
            if spec.open.as_deref() == Some(event)
                && matches!(
                    self.ctx.get(sock).map(String::as_str),
                    Some("idle" | "closed" | "failed") | None
                )
            {
                self.ctx.insert(sock.clone(), "connecting".into());
                self.attempts.insert(sock.clone(), 0);
            }
        }
        // pressing the event that loads a resource puts it in flight
        for (res, spec) in &self.m.resources {
            if spec.load.as_deref() == Some(event) {
                self.ctx.insert(res.clone(), "loading".into());
            }
        }
        self.recompute_derived();
        self.persist();
        Ok(())
    }

    fn step(&mut self, st: &Step) -> Result<(), String> {
        match st {
            Step::Press { event, arg } => self.fire(event, arg.as_deref()),
            Step::Respond {
                resource,
                outcome,
                with,
            } => {
                let Some(spec) = self.m.resources.get(resource) else {
                    return Err(format!("`{resource}` is not a resource of this machine"));
                };
                if self.ctx.get(resource).map(String::as_str) != Some("loading") {
                    return Err(format!(
                        "`{resource}` answers {outcome}, but no request is in flight (it is `{}`)",
                        self.ctx.get(resource).cloned().unwrap_or_default()
                    ));
                }
                if matches!(outcome.as_str(), "idle" | "loading")
                    || !spec.states().contains(outcome)
                {
                    return Err(format!(
                        "`{outcome}` is not an answer of `{resource}` (one of: {})",
                        spec.states()
                            .into_iter()
                            .filter(|s| s != "idle" && s != "loading")
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                self.ctx.insert(resource.clone(), outcome.clone());
                for (k, v) in with {
                    self.apply_set(k, &format!("={v}"), None);
                }
                self.recompute_derived();
                Ok(())
            }
            Step::Socket { socket, outcome } => {
                let Some(spec) = self.m.sockets.get(socket) else {
                    return Err(format!("`{socket}` is not a socket of this machine"));
                };
                let now = self.ctx.get(socket).cloned().unwrap_or_default();
                let used = self.attempts.get(socket).copied().unwrap_or(0);
                let next = match (outcome.as_str(), now.as_str()) {
                    ("open", "connecting" | "reconnecting") => {
                        self.attempts.insert(socket.clone(), 0);
                        "open"
                    }
                    ("drop", "connecting" | "open" | "reconnecting") => {
                        if f64::from(used) < spec.retry_max.unwrap_or(0.0) {
                            self.attempts.insert(socket.clone(), used + 1);
                            "reconnecting"
                        } else {
                            "failed"
                        }
                    }
                    ("close", "open") => "closed",
                    ("open" | "drop" | "close", _) => {
                        return Err(format!("`{socket}` cannot {outcome} while it is `{now}`"))
                    }
                    _ => {
                        return Err(format!(
                            "`{outcome}` is not something a socket does (open, drop or close)"
                        ))
                    }
                };
                self.ctx.insert(socket.clone(), next.into());
                self.recompute_derived();
                Ok(())
            }
            Step::Message { socket, kind, with } => {
                let Some(spec) = self.m.sockets.get(socket) else {
                    return Err(format!("`{socket}` is not a socket of this machine"));
                };
                let now = self.ctx.get(socket).cloned().unwrap_or_default();
                if now != "open" {
                    return Err(format!(
                        "protocol error: `{kind}` arrived on `{socket}` while it is `{now}`, not open"
                    ));
                }
                let Some(msg) = spec.messages.get(kind) else {
                    return Err(format!(
                        "`{socket}` declares no message `{kind}` (it has: {})",
                        spec.messages.keys().cloned().collect::<Vec<_>>().join(", ")
                    ));
                };
                if let Some(why) = payload_problem(msg.payload.as_ref(), with.as_deref()) {
                    return Err(format!("the payload of `{kind}` is rejected: {why}"));
                }
                let before = self.ctx.clone();
                self.run_update(&msg.update, &before, with.as_deref());
                self.recompute_derived();
                self.persist();
                Ok(())
            }
            Step::Environment(vals) => {
                for (k, v) in vals {
                    if !self.m.environment.contains(k)
                        || self.m.sockets.contains_key(k)
                        || self.m.files.contains_key(k)
                    {
                        return Err(format!("`{k}` is not an environment key of this machine"));
                    }
                    if !self.m.choices[k].options.contains(v) {
                        return Err(format!("`{v}` is not a value of the environment key `{k}`"));
                    }
                    self.ctx.insert(k.clone(), v.clone());
                }
                self.recompute_derived();
                Ok(())
            }
            Step::File { name, mime, kb } => {
                let Some(spec) = self.m.files.get(name) else {
                    return Err(format!("`{name}` is not a file pick of this machine"));
                };
                let v = spec.verdict(mime, *kb);
                self.ctx.insert(name.clone(), v.into());
                self.recompute_derived();
                Ok(())
            }
            Step::Input(vals) => {
                for (k, v) in vals {
                    if !(self.m.ints.contains_key(k) || self.m.context.contains_key(k))
                        || self.m.environment.contains(k)
                        || self.m.derived.contains_key(k)
                    {
                        return Err(format!("`{k}` is not a key the user can edit"));
                    }
                    self.apply_set(k, &format!("={v}"), None);
                }
                self.recompute_derived();
                self.persist();
                Ok(())
            }
            Step::Reload(seed) => {
                self.reload(seed);
                Ok(())
            }
            Step::Key(chord) => {
                let norm = crate::model::normalize_chord(chord)
                    .map_err(|why| format!("`{chord}` is not a chord: {why}"))?;
                let Some(ev) = self.m.states[&self.state].keys.get(&norm).cloned() else {
                    return Err(format!(
                        "the state `{}` has no shortcut `{norm}` (it has: {})",
                        self.state,
                        self.m.states[&self.state]
                            .keys
                            .keys()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                };
                self.fire(&ev, None)
            }
            Step::Tick(ms) => {
                self.elapsed += ms;
                if let Some((after, _)) = self.m.states[&self.state].after.clone() {
                    if self.elapsed >= after {
                        return self.fire("$after", None);
                    }
                }
                Ok(())
            }
            Step::Expect(e) => self.expect(e),
        }
    }

    /// Write the persisted keys through the storage port (a full disk makes the write fail).
    fn persist(&mut self) {
        let Some(sp) = &self.m.storage else { return };
        if self.storage_full {
            if let Some(s) = &sp.status {
                self.ctx.insert(s.clone(), "failed".into());
            }
            return;
        }
        let values = sp
            .keys
            .iter()
            .filter_map(|k| self.ctx.get(k).map(|v| (k.clone(), v.clone())))
            .collect();
        self.stored = Some((sp.version, values));
        if let Some(s) = &sp.status {
            self.ctx.insert(s.clone(), "ok".into());
        }
    }

    /// Start again: defaults first, then whatever storage holds, migrated and held to the declared domains.
    fn reload(&mut self, seed: &Seed) {
        let m = self.m;
        self.state = m.initial.clone();
        self.elapsed = 0.0;
        self.ctx = m.context.clone().into_iter().collect();
        for k in m.resources.keys() {
            self.ctx.insert(k.clone(), "idle".into());
        }
        self.attempts.clear();
        for (k, i) in &m.ints {
            self.ctx.insert(k.clone(), format!("{}", i.initial));
        }
        self.storage_full = matches!(seed, Seed::Full);
        let data = match seed {
            Seed::Stored | Seed::Full => self.stored.clone(),
            Seed::Data(v, vals) => Some((*v, vals.clone())),
            Seed::Empty | Seed::Corrupt => None,
        };
        if let (Some(sp), Some((mut version, mut values))) = (&m.storage, data) {
            // older data goes through the migrations, one version at a time; newer data is not understood
            while version < sp.version {
                let Some(mg) = sp.migrations.iter().find(|g| g.from == version) else {
                    break;
                };
                let Some(session) = self.session else { break };
                let obj: Vec<String> = values
                    .iter()
                    .map(|(k, v)| {
                        if v.parse::<f64>().is_ok() {
                            format!("{}:{v}", json_str(k))
                        } else {
                            format!("{}:{}", json_str(k), json_str(v))
                        }
                    })
                    .collect();
                let Ok(o) = session.call(mg.fn_id, &format!("[{{{}}}]", obj.join(","))) else {
                    break;
                };
                if let Ok(serde_json::Value::Object(patch)) =
                    serde_json::from_str::<serde_json::Value>(&o)
                {
                    for (k, v) in patch {
                        let text = match &v {
                            serde_json::Value::String(s) => s.clone(),
                            other => other.to_string(),
                        };
                        values.insert(k, text);
                    }
                }
                version += 1;
            }
            // data of an older version that could not be migrated (or is discarded) restores nothing
            if version == sp.version {
                for k in &sp.keys {
                    let Some(v) = values.get(k) else { continue };
                    let jv = if m.ints.contains_key(k) {
                        v.parse::<f64>()
                            .ok()
                            .map_or(serde_json::Value::Null, |n| serde_json::json!(n))
                    } else {
                        serde_json::Value::String(v.clone())
                    };
                    if crate::fn_check::value_problem(m, k, &jv).is_none() {
                        self.ctx.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        self.recompute_derived();
    }

    fn visible_ids(&self) -> BTreeSet<String> {
        let view = &self.m.states[&self.state].view;
        let mut atoms = BTreeSet::new();
        crate::machine_check::collect_when_atoms(view, &mut atoms);
        let assign: BTreeMap<String, bool> = atoms
            .iter()
            .map(|n| (n.clone(), Atom::parse(n).holds(&self.ctx)))
            .collect();
        let mut out = BTreeSet::new();
        crate::machine_check::visible_node_ids(view, &assign, &mut out);
        out
    }

    fn expect(&self, e: &Expect) -> Result<(), String> {
        if let Some(s) = &e.state {
            if *s != self.state {
                return Err(format!("expected state `{s}`, but it is `{}`", self.state));
            }
        }
        for (k, v) in &e.ctx {
            let got = self.ctx.get(k).map_or("", String::as_str);
            if got != v {
                return Err(format!("expected `{k}` to be `{v}`, but it is `{got}`"));
            }
        }
        if let Some(f) = &e.focus {
            if self.focus.as_ref() != Some(f) {
                return Err(format!(
                    "expected focus on `{f}`, but it is on `{}`",
                    self.focus.clone().unwrap_or_else(|| "nothing".into())
                ));
            }
        }
        if let Some(c) = &e.copied {
            if self.copied.as_ref() != Some(c) {
                return Err(format!(
                    "expected `{c}` on the clipboard, but it holds `{}`",
                    self.copied.clone().unwrap_or_else(|| "nothing".into())
                ));
            }
        }
        let vis = self.visible_ids();
        for id in &e.visible {
            if !vis.contains(id) {
                return Err(format!(
                    "expected `{id}` to be shown in state `{}`, but it is hidden",
                    self.state
                ));
            }
        }
        for id in &e.hidden {
            if vis.contains(id) {
                return Err(format!(
                    "expected `{id}` to be hidden in state `{}`, but it is shown",
                    self.state
                ));
            }
        }
        Ok(())
    }
}

/// The final state and context of a run (for tests and tools).
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub state: String,
    pub ctx: BTreeMap<String, String>,
}

/// Run one scenario from the machine's initial state. `Ok` carries the final state; `Err` the first failure.
pub fn run(m: &Machine, session: Option<&Session>, sc: &Scenario) -> Result<Outcome, Failure> {
    let mut sim = Sim {
        m,
        session,
        state: m.initial.clone(),
        ctx: m.context.clone().into_iter().collect(),
        elapsed: 0.0,
        stored: None,
        storage_full: false,
        attempts: BTreeMap::new(),
        focus: None,
        copied: None,
    };
    for k in m.resources.keys() {
        sim.ctx.insert(k.clone(), "idle".into());
    }
    // ints start at their declared initial value (scenarios may expect them before any transition touched them)
    for (k, i) in &m.ints {
        sim.ctx
            .entry(k.clone())
            .or_insert_with(|| format!("{}", i.initial));
    }
    sim.recompute_derived();
    let mut trace = Vec::new();
    for (i, st) in sc.steps.iter().enumerate() {
        trace.push(describe(st));
        if let Err(message) = sim.step(st) {
            return Err(Failure {
                scenario: sc.name.clone(),
                step: i + 1,
                trace,
                message,
            });
        }
    }
    Ok(Outcome {
        state: sim.state,
        ctx: sim.ctx,
    })
}

/// Parse `scenarios` of a machine from the IR value tree.
pub fn parse(v: &crate::value::Value, at: u32) -> Result<Vec<Scenario>, crate::value::Unsupported> {
    use crate::value::{unsupported, Value};
    let Value::Arr(items) = v else {
        return unsupported(at, "`scenarios` must be an array of { name, steps }");
    };
    let text = |v: &Value| -> Option<String> {
        match v {
            Value::Str(s) => Some(s.clone()),
            Value::Num(n) => Some(format!("{n}")),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        }
    };
    let mut out = Vec::new();
    for it in items {
        let Value::Obj(_, o) = it else {
            return unsupported(at, "a scenario is { name, steps: [...] }");
        };
        let name = o.get("name").and_then(text).unwrap_or_default();
        let Some(Value::Arr(steps)) = o.get("steps") else {
            return unsupported(at, "a scenario needs `steps: [...]`");
        };
        let mut parsed = Vec::new();
        for s in steps {
            let Value::Obj(_, so) = s else {
                return unsupported(
                    at,
                    "a step is { press } | { respond } | { tick } | { expect }",
                );
            };
            let step = if let Some(e) = so.get("press") {
                Step::Press {
                    event: text(e).unwrap_or_default(),
                    arg: so.get("arg").and_then(text),
                }
            } else if let Some(r) = so.get("respond") {
                let mut with = BTreeMap::new();
                if let Some(Value::Obj(_, w)) = so.get("with") {
                    for (k, v) in w {
                        if let Some(t) = text(v) {
                            with.insert(k.clone(), t);
                        }
                    }
                }
                Step::Respond {
                    resource: text(r).unwrap_or_default(),
                    outcome: so.get("as").and_then(text).unwrap_or_else(|| "ok".into()),
                    with,
                }
            } else if let Some(Value::Obj(_, e)) = so.get("environment") {
                let mut vals = BTreeMap::new();
                for (k, v) in e {
                    if let Some(t) = text(v) {
                        vals.insert(k.clone(), t);
                    }
                }
                Step::Environment(vals)
            } else if let Some(s) = so.get("socket") {
                Step::Socket {
                    socket: text(s).unwrap_or_default(),
                    outcome: so.get("as").and_then(text).unwrap_or_else(|| "open".into()),
                }
            } else if let Some(s) = so.get("message") {
                let name = text(s).unwrap_or_default();
                let Some((socket, kind)) = name.split_once('.') else {
                    return unsupported(at, "`message` is \"socket.kind\"");
                };
                Step::Message {
                    socket: socket.to_string(),
                    kind: kind.to_string(),
                    with: so.get("with").and_then(text),
                }
            } else if let Some(r) = so.get("reload") {
                Step::Reload(match r {
                    Value::Str(s) if s == "stored" => Seed::Stored,
                    Value::Str(s) if s == "empty" => Seed::Empty,
                    Value::Str(s) if s == "corrupt" => Seed::Corrupt,
                    Value::Str(s) if s == "full" => Seed::Full,
                    Value::Obj(_, d) => {
                        let version = match d.get("version") {
                            Some(Value::Num(n)) => *n as u32,
                            _ => 1,
                        };
                        let mut vals = BTreeMap::new();
                        if let Some(Value::Obj(_, vs)) = d.get("values") {
                            for (k, v) in vs {
                                if let Some(t) = text(v) {
                                    vals.insert(k.clone(), t);
                                }
                            }
                        }
                        Seed::Data(version, vals)
                    }
                    _ => return unsupported(at, "`reload` is \"stored\", \"empty\", \"corrupt\", \"full\" or { version, values }"),
                })
            } else if let Some(f) = so.get("file") {
                Step::File {
                    name: text(f).unwrap_or_default(),
                    mime: so.get("type").and_then(text).unwrap_or_default(),
                    kb: match so.get("kb") {
                        Some(Value::Num(n)) => *n,
                        _ => 0.0,
                    },
                }
            } else if let Some(Value::Obj(_, e)) = so.get("input") {
                let mut vals = BTreeMap::new();
                for (k, v) in e {
                    if let Some(t) = text(v) {
                        vals.insert(k.clone(), t);
                    }
                }
                Step::Input(vals)
            } else if let Some(k) = so.get("key") {
                Step::Key(text(k).unwrap_or_default())
            } else if let Some(t) = so.get("tick") {
                match t {
                    Value::Num(n) if *n >= 0.0 => Step::Tick(*n),
                    _ => return unsupported(at, "`tick` is a number of milliseconds"),
                }
            } else if let Some(Value::Obj(_, e)) = so.get("expect") {
                let list = |k: &str| -> Vec<String> {
                    match e.get(k) {
                        Some(Value::Arr(xs)) => xs.iter().filter_map(text).collect(),
                        _ => vec![],
                    }
                };
                let mut ctx = BTreeMap::new();
                if let Some(Value::Obj(_, c)) = e.get("ctx") {
                    for (k, v) in c {
                        if let Some(t) = text(v) {
                            ctx.insert(k.clone(), t);
                        }
                    }
                }
                Step::Expect(Expect {
                    state: e.get("state").and_then(text),
                    ctx,
                    visible: list("visible"),
                    hidden: list("hidden"),
                    focus: e.get("focus").and_then(text),
                    copied: e.get("copied").and_then(text),
                })
            } else {
                return unsupported(
                    at,
                    "a step is { press } | { respond } | { tick } | { expect }",
                );
            };
            parsed.push(step);
        }
        out.push(Scenario {
            name,
            steps: parsed,
        });
    }
    Ok(out)
}
