//! Minimal MCP server over stdio (newline-delimited JSON-RPC 2.0). SUI-SPEC-MCP.

use crate::{check_paths, components, rules_json};
use safeui_check::explain::explain;
use safeui_diag::to_json;
use safeui_rules::Rules;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

pub fn serve(rules: &Rules) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle_line(&line, rules) {
            writeln!(out, "{reply}")?;
            out.flush()?;
        }
    }
    Ok(())
}

/// Returns the reply for one request line; notifications (no id) yield `None`.
pub fn handle_line(line: &str, rules: &Rules) -> Option<String> {
    let req: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(error(Value::Null, -32700, &format!("parse error: {e}"))),
    };
    let id = req.get("id").cloned()?;
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "safeui", "version": env!("CARGO_PKG_VERSION")}
        }),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => call_tool(&params, rules),
        _ => return Some(error(id, -32601, "method not found")),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string())
}

fn error(id: Value, code: i32, message: &str) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}).to_string()
}

fn tools() -> Value {
    let obj =
        |props: Value, req: Value| json!({"type": "object", "properties": props, "required": req});
    json!([
        {"name": "check", "description": "Run SafeUI checks on files/directories; returns the versioned JSON diagnostics report.",
         "inputSchema": obj(json!({"paths": {"type": "array", "items": {"type": "string"}}}), json!(["paths"]))},
        {"name": "explain", "description": "Explain a diagnostic code with good and bad examples.",
         "inputSchema": obj(json!({"code": {"type": "string"}}), json!(["code"]))},
        {"name": "get_rules", "description": "Return the active rules (palette, spacing scale, forbidden APIs/props).",
         "inputSchema": obj(json!({}), json!([]))},
        {"name": "get_component_spec", "description": "Return the available components and their props.",
         "inputSchema": obj(json!({}), json!([]))}
    ])
}

fn call_tool(params: &Value, rules: &Rules) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(Value::Null);
    let res: Result<String, String> = match name {
        "check" => {
            let paths: Vec<String> = args
                .get("paths")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|p| p.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            check_paths(rules, &paths).map(|(d, _)| to_json(&d))
        }
        "explain" => {
            let code = args.get("code").and_then(Value::as_str).unwrap_or("");
            explain(code)
                .map(|e| {
                    json!({"code": e.code, "title": e.title, "why": e.why, "bad": e.bad, "good": e.good})
                        .to_string()
                })
                .ok_or_else(|| format!("unknown diagnostic code {code}"))
        }
        "get_rules" => Ok(rules_json(rules)),
        "get_component_spec" => Ok(components::SPEC.to_string()),
        other => Err(format!("unknown tool {other}")),
    };
    match res {
        Ok(text) => json!({"content": [{"type": "text", "text": text}], "isError": false}),
        Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> Rules {
        safeui_rules::parse(
            "version: 1\npalette: [primary]\nspace_steps: [0]\nforbidden_apis: []\nforbidden_props: []\n",
        )
        .unwrap()
    }

    fn call(line: &str) -> Value {
        serde_json::from_str(&handle_line(line, &rules()).unwrap()).unwrap()
    }

    #[test]
    fn lists_the_four_tools() {
        // SUI-SPEC-MCP
        let r = call(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        let names: Vec<_> = r["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["check", "explain", "get_rules", "get_component_spec"]
        );
    }

    #[test]
    fn notifications_get_no_reply_and_unknown_methods_error() {
        // SUI-SPEC-MCP
        let note = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        assert!(handle_line(note, &rules()).is_none());
        let r = call(r#"{"jsonrpc":"2.0","id":2,"method":"nope"}"#);
        assert_eq!(r["error"]["code"], -32601);
    }

    #[test]
    fn explain_and_get_rules_tools_work() {
        // SUI-SPEC-MCP
        let r = call(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"explain","arguments":{"code":"SUI0001"}}}"#,
        );
        assert_eq!(r["result"]["isError"], false);
        let r =
            call(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"get_rules"}}"#);
        assert!(r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("primary"));
        let r = call(
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"explain","arguments":{"code":"X"}}}"#,
        );
        assert_eq!(r["result"]["isError"], true);
    }
}
