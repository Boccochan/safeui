//! The review ledger (SUI-SPEC-M-LEDGER): what cannot be computed becomes a `needs_review` finding with two
//! exits, change the approach or record a review. A review is an entry in a committed JSON file, keyed by a hash of
//! what was reviewed (the finding and the exact text of the file), so any edit to the file brings the finding back.
//! The check is deterministic: every `needs_review` finding either has an entry whose key matches or stays.

use safeui_diag::{Diagnostic, Severity};
use std::collections::BTreeMap;

/// FNV-1a, 64 bit, as 16 hex digits. Stable across platforms; keys are for matching, not security.
pub fn fnv64(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The key of a finding: its code, place and message, and the text of the file (CRLF normalised).
pub fn key(d: &Diagnostic, file_text: &str) -> String {
    fnv64(&format!(
        "{}|{}|{}|{}",
        d.code,
        d.location.file,
        d.message,
        file_text.replace("\r\n", "\n")
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub reviewer: String,
    pub note: String,
}

pub type Ledger = BTreeMap<String, Entry>;

/// Read a ledger: `[{ "key", "reviewer": "human"|"ai", "note": "why this is acceptable" }, ...]`.
pub fn parse(json: &str) -> Result<Ledger, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("the ledger is not valid JSON: {e}"))?;
    let items = v.as_array().ok_or("the ledger must be a JSON array")?;
    let mut out = Ledger::new();
    for (i, it) in items.iter().enumerate() {
        let get = |k: &str| it.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let (key, reviewer, note) = (get("key"), get("reviewer"), get("note"));
        if key.len() != 16 || !key.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("ledger entry {i}: `key` must be 16 hex digits"));
        }
        if reviewer != "human" && reviewer != "ai" {
            return Err(format!(
                "ledger entry {i}: `reviewer` must be \"human\" or \"ai\""
            ));
        }
        if note.trim().is_empty() {
            return Err(format!(
                "ledger entry {i}: `note` must say why the finding is acceptable"
            ));
        }
        if out.insert(key.clone(), Entry { reviewer, note }).is_some() {
            return Err(format!("ledger entry {i}: the key {key} appears twice"));
        }
    }
    Ok(out)
}

/// Turn every `needs_review` finding that has a matching entry into a `warning` that says who reviewed it.
/// `texts` maps a file name to its source text.
pub fn apply(diags: &mut [Diagnostic], ledger: &Ledger, texts: &BTreeMap<String, String>) {
    for d in diags
        .iter_mut()
        .filter(|d| d.severity == Severity::NeedsReview)
    {
        let Some(text) = texts.get(&d.location.file) else {
            continue;
        };
        if let Some(e) = ledger.get(&key(d, text)) {
            d.severity = Severity::Warning;
            d.message = format!("{} [reviewed by {}: {}]", d.message, e.reviewer, e.note);
        }
    }
}

/// A template for the entries a file still needs: every `needs_review` finding with its key. Reviewer and note are
/// left empty on purpose: a person (or an AI that looked) fills them in.
pub fn template(diags: &[Diagnostic], texts: &BTreeMap<String, String>) -> serde_json::Value {
    let items: Vec<serde_json::Value> = diags
        .iter()
        .filter(|d| d.severity == Severity::NeedsReview)
        .filter_map(|d| {
            texts.get(&d.location.file).map(|t| {
                serde_json::json!({
                    "key": key(d, t), "reviewer": "", "note": "",
                    "code": d.code, "file": d.location.file, "message": d.message
                })
            })
        })
        .collect();
    serde_json::Value::Array(items)
}
