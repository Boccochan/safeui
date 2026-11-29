//! Contract tests from recorded traffic (SUI-SPEC-M-CONTRACT): the mocks (MSW handlers, scenarios) are only as
//! good as the declared `responses`; a recorded exchange with the real service says whether they still match.
//! Recordings are a JSON array of `{ "request": "GET /api/todos", "status": 200, "body": ... }`. The check is
//! deterministic and needs no network: it is run by CI against a committed recording, or by a scheduled job that
//! refreshes the recording from the real service.

use serde_json::Value;

/// How a recorded value differs from the declared example, or `None` when it has the same shape: the same type,
/// every declared key present (extra keys are allowed), every array element shaped like the declared first element.
pub fn shape_diff(declared: &Value, recorded: &Value, path: &str) -> Option<String> {
    match (declared, recorded) {
        (Value::Object(d), Value::Object(r)) => {
            for (k, dv) in d {
                match r.get(k) {
                    None => return Some(format!("{path}.{k} is missing")),
                    Some(rv) => {
                        if let Some(e) = shape_diff(dv, rv, &format!("{path}.{k}")) {
                            return Some(e);
                        }
                    }
                }
            }
            None
        }
        (Value::Array(d), Value::Array(r)) => {
            let first = d.first()?;
            r.iter()
                .enumerate()
                .find_map(|(i, rv)| shape_diff(first, rv, &format!("{path}[{i}]")))
        }
        (Value::String(_), Value::String(_))
        | (Value::Bool(_), Value::Bool(_))
        | (Value::Null, Value::Null) => None,
        (Value::Number(_), Value::Number(_)) => None,
        (d, r) => Some(format!(
            "{path} is {} but the contract says {}",
            kind(r),
            kind(d)
        )),
    }
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// One finding per recorded exchange that does not fit the declared contract of the resource it belongs to.
pub fn check(
    machines: &[safeui_check::model::Machine],
    recorded: &Value,
) -> Result<Vec<String>, String> {
    let items = recorded
        .as_array()
        .ok_or("the recording must be a JSON array of { request, status, body }")?;
    let mut out = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let request = it["request"]
            .as_str()
            .ok_or(format!("recording {i}: `request` must be \"METHOD /path\""))?;
        let status = it["status"]
            .as_u64()
            .ok_or(format!("recording {i}: `status` must be a number"))?
            as u32;
        let mut owners = Vec::new();
        for m in machines {
            for (res, spec) in &m.resources {
                if let Some((method, path)) = &spec.request {
                    if format!("{method} {path}") == request {
                        owners.push((m.id.clone(), res.clone(), spec.clone()));
                    }
                }
            }
        }
        if owners.is_empty() {
            out.push(format!(
                "{request}: no resource declares this request (the app does not know it)"
            ));
            continue;
        }
        for (mid, res, spec) in owners {
            // several outcomes can share a status (ok and empty are both 200): the body must fit one of them
            let mut candidates: Vec<(&String, &String)> = spec
                .responses
                .iter()
                .filter(|(_, (s, _))| *s == status)
                .map(|(o, (_, b))| (o, b))
                .collect();
            // an explicit JSON Schema is the contract: outcomes that have one decide, the shape of an
            // example (which a loosely declared `empty` would satisfy) only counts when none has a schema
            if candidates
                .iter()
                .any(|(o, _)| spec.schemas.contains_key(*o))
            {
                candidates.retain(|(o, _)| spec.schemas.contains_key(*o));
            }
            if candidates.is_empty() {
                out.push(format!(
                    "{request} -> {status}: `{mid}.{res}` declares no response with this status (declared: {})",
                    spec.responses
                        .iter()
                        .map(|(o, (s, _))| format!("{o}={s}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                continue;
            }
            let mut failures: Vec<String> = Vec::new();
            let mut fits = false;
            for (outcome, body) in &candidates {
                // a declared JSON Schema is the contract; without one, the shape of the declared example is
                let why = if let Some(schema) = spec.schemas.get(*outcome) {
                    let errors = safeui_check::schema::validate(schema, &it["body"].to_string());
                    errors.first().map(|w| {
                        let more = if errors.len() > 1 {
                            format!(" (+{} more)", errors.len() - 1)
                        } else {
                            String::new()
                        };
                        format!("schema: {w}{more}")
                    })
                } else {
                    let declared: Value = serde_json::from_str(body).unwrap_or(Value::Null);
                    shape_diff(&declared, &it["body"], "body")
                };
                match why {
                    None => {
                        fits = true;
                        break;
                    }
                    Some(w) => failures.push(format!(
                        "{request} -> {status} ({mid}.{res}, outcome `{outcome}`): {w}"
                    )),
                }
            }
            if !fits {
                out.extend(failures);
            }
        }
    }
    out.sort();
    Ok(out)
}
