//! Built-in Model Context Protocol (`greenlight mcp`) JSON-RPC 2.0 server over stdio (`E2.4`).
//!
//! Exposes four fast, zero-JVM tools for AI coding agents:
//! - `greenlight_check`: run checks on a project or subset of files, returning compact `agent` or `json` output
//! - `greenlight_fix`: apply safe `ktlint` / `lint` / `greenlight` auto-fixes (or dry-run)
//! - `greenlight_explain`: inspect a rule's origin, maturity, typing needs, and remediation
//! - `greenlight_rules`: list rules filtered by maturity (`stable`/`beta`), origin, or unported status

use crate::json::{self, obj, Value};
use std::io::{self, BufRead, Write};

const PROTOCOL_VERSION: &str = "2024-11-05";

/// Serve MCP JSON-RPC requests from `reader` and write responses to `writer` until EOF.
pub fn serve<R: BufRead, W: Write>(mut reader: R, mut writer: W) -> Result<(), String> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| format!("mcp read: {e}"))?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Also accept Content-Length framed messages if a client sends LSP-style headers.
        let payload = if let Some(rest) = trimmed.strip_prefix("Content-Length:").or_else(|| trimmed.strip_prefix("content-length:")) {
            let len: usize = rest.trim().parse().map_err(|e| format!("bad Content-Length: {e}"))?;
            // Consume remaining header lines until blank line.
            loop {
                line.clear();
                let hn = reader.read_line(&mut line).map_err(|e| format!("mcp header read: {e}"))?;
                if hn == 0 || line.trim().is_empty() {
                    break;
                }
            }
            let mut buf = vec![0u8; len];
            reader.read_exact(&mut buf).map_err(|e| format!("mcp body read: {e}"))?;
            String::from_utf8(buf).map_err(|e| format!("mcp utf-8: {e}"))?
        } else {
            trimmed.to_string()
        };
        let req = match json::parse(&payload) {
            Ok(v) => v,
            Err(e) => {
                let err = error_response(Value::Null, -32700, &format!("parse error: {e}"));
                writeln!(writer, "{}", err.to_json()).map_err(|e| e.to_string())?;
                writer.flush().map_err(|e| e.to_string())?;
                continue;
            }
        };
        if let Some(resp) = handle_request(&req) {
            writeln!(writer, "{}", resp.to_json()).map_err(|e| e.to_string())?;
            writer.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn handle_request(req: &Value) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = req.get("id").cloned();
    // Notifications have no id and expect no response.
    let id = match id {
        Some(id) => id,
        None => return None,
    };
    let params = req.get("params");
    match method {
        "initialize" => Some(ok_response(
            id,
            obj([
                ("protocolVersion", Value::Str(PROTOCOL_VERSION.into())),
                ("capabilities", obj([("tools", obj([]))])),
                (
                    "serverInfo",
                    obj([
                        ("name", Value::Str("greenlight".into())),
                        ("version", Value::Str(env!("CARGO_PKG_VERSION").into())),
                    ]),
                ),
            ]),
        )),
        "ping" => Some(ok_response(id, obj([]))),
        "tools/list" => Some(ok_response(id, obj([("tools", Value::Array(tool_schemas()))]))),
        "tools/call" => {
            let name = params.and_then(|p| p.get("name")).and_then(Value::as_str).unwrap_or("");
            let args = params.and_then(|p| p.get("arguments"));
            Some(dispatch_tool(id, name, args))
        }
        other => Some(error_response(id, -32601, &format!("method not found: {other}"))),
    }
}

fn tool_schemas() -> Vec<Value> {
    vec![
        obj([
            ("name", Value::Str("greenlight_check".into())),
            (
                "description",
                Value::Str("Run greenlight static analysis (detekt, compose-rules, ktlint, Android lint, greenlight rules) and return compact token-efficient diagnostics.".into()),
            ),
            (
                "inputSchema",
                obj([
                    ("type", Value::Str("object".into())),
                    (
                        "properties",
                        obj([
                            ("path", obj([("type", Value::Str("string".into())), ("description", Value::Str("Project root or file/directory to check".into()))])),
                            ("paths", obj([("type", Value::Str("array".into())), ("items", obj([("type", Value::Str("string".into()))]))])),
                            ("changed_since", obj([("type", Value::Str("string".into()))])),
                            ("staged", obj([("type", Value::Str("boolean".into()))])),
                            ("only", obj([("type", Value::Str("string".into()))])),
                            ("only_set", obj([("type", Value::Str("string".into()))])),
                            ("ktlint", obj([("type", Value::Str("boolean".into()))])),
                            ("no_types", obj([("type", Value::Str("boolean".into()))])),
                            ("no_baseline", obj([("type", Value::Str("boolean".into()))])),
                            ("format", obj([("type", Value::Str("string".into())), ("enum", Value::Array(vec![Value::Str("agent".into()), Value::Str("json".into()), Value::Str("text".into())]))])),
                        ]),
                    ),
                    ("required", Value::Array(vec![Value::Str("path".into())])),
                ]),
            ),
        ]),
        obj([
            ("name", Value::Str("greenlight_fix".into())),
            (
                "description",
                Value::Str("Apply safe ktlint, Android lint, and greenlight auto-fixes to Kotlin/XML files (supports dry_run).".into()),
            ),
            (
                "inputSchema",
                obj([
                    ("type", Value::Str("object".into())),
                    (
                        "properties",
                        obj([
                            ("path", obj([("type", Value::Str("string".into()))])),
                            ("all", obj([("type", Value::Str("boolean".into())), ("description", Value::Str("Run --lint, --greenlight, and ktlint formatting in one pass".into()))])),
                            ("dry_run", obj([("type", Value::Str("boolean".into()))])),
                            ("lint", obj([("type", Value::Str("boolean".into()))])),
                            ("greenlight", obj([("type", Value::Str("boolean".into()))])),
                            ("only", obj([("type", Value::Str("string".into()))])),
                            ("include", obj([("type", Value::Str("string".into()))])),
                            ("exclude", obj([("type", Value::Str("string".into()))])),
                        ]),
                    ),
                    ("required", Value::Array(vec![Value::Str("path".into())])),
                ]),
            ),
        ]),
        obj([
            ("name", Value::Str("greenlight_explain".into())),
            ("description", Value::Str("Explain a rule's origin, maturity tier, typing requirement, and remediation.".into())),
            (
                "inputSchema",
                obj([
                    ("type", Value::Str("object".into())),
                    ("properties", obj([("rule", obj([("type", Value::Str("string".into()))]))])),
                    ("required", Value::Array(vec![Value::Str("rule".into())])),
                ]),
            ),
        ]),
        obj([
            ("name", Value::Str("greenlight_rules".into())),
            ("description", Value::Str("List greenlight rules with maturity tier and typing status.".into())),
            (
                "inputSchema",
                obj([
                    ("type", Value::Str("object".into())),
                    (
                        "properties",
                        obj([
                            ("maturity", obj([("type", Value::Str("string".into())), ("enum", Value::Array(vec![Value::Str("stable".into()), Value::Str("beta".into())]))])),
                            ("unported", obj([("type", Value::Str("boolean".into()))])),
                        ]),
                    ),
                ]),
            ),
        ]),
    ]
}

fn dispatch_tool(id: Value, name: &str, args: Option<&Value>) -> Value {
    let res = match name {
        "greenlight_check" => tool_check(args),
        "greenlight_fix" => tool_fix(args),
        "greenlight_explain" => tool_explain(args),
        "greenlight_rules" => tool_rules(args),
        other => Err(format!("unknown tool: {other}")),
    };
    match res {
        Ok(text) => ok_response(
            id,
            obj([
                ("content", Value::Array(vec![obj([("type", Value::Str("text".into())), ("text", Value::Str(text))])])),
                ("isError", Value::Bool(false)),
            ]),
        ),
        Err(msg) => ok_response(
            id,
            obj([
                ("content", Value::Array(vec![obj([("type", Value::Str("text".into())), ("text", Value::Str(msg))])])),
                ("isError", Value::Bool(true)),
            ]),
        ),
    }
}

fn tool_check(args: Option<&Value>) -> Result<String, String> {
    let args = args.ok_or_else(|| "missing arguments".to_string())?;
    let root = args.get("path").and_then(Value::as_str).ok_or_else(|| "missing required `path`".to_string())?;
    let mut argv = vec!["greenlight".to_string(), "check".to_string()];
    if let Some(paths) = args.get("paths").and_then(Value::as_array) {
        argv.push("--root".into());
        argv.push(root.into());
        for p in paths {
            if let Some(s) = p.as_str() {
                argv.push(s.into());
            }
        }
    } else {
        argv.push(root.into());
    }
    let fmt = args.get("format").and_then(Value::as_str).unwrap_or("agent");
    argv.push("--format".into());
    argv.push(fmt.into());
    if let Some(cs) = args.get("changed_since").and_then(Value::as_str) {
        argv.push("--changed-since".into());
        argv.push(cs.into());
    }
    if args.get("staged").and_then(Value::as_bool) == Some(true) {
        argv.push("--staged".into());
    }
    if let Some(only) = args.get("only").and_then(Value::as_str) {
        argv.push("--only".into());
        argv.push(only.into());
    }
    if let Some(set) = args.get("only_set").and_then(Value::as_str) {
        argv.push("--only-set".into());
        argv.push(set.into());
    }
    if args.get("ktlint").and_then(Value::as_bool) == Some(true) {
        argv.push("--ktlint".into());
    }
    if args.get("no_types").and_then(Value::as_bool) == Some(true) {
        argv.push("--no-types".into());
    }
    if args.get("no_baseline").and_then(Value::as_bool) == Some(true) {
        argv.push("--no-baseline".into());
    }
    let (code, out) = crate::cli::run_capture(argv)?;
    if code == 2 {
        return Err(out);
    }
    Ok(if out.is_empty() { "SUMMARY: 0 findings across 0 files".to_string() } else { out })
}

fn tool_fix(args: Option<&Value>) -> Result<String, String> {
    let args = args.ok_or_else(|| "missing arguments".to_string())?;
    let root = args.get("path").and_then(Value::as_str).ok_or_else(|| "missing required `path`".to_string())?;
    let mut argv = vec!["greenlight".to_string(), "fix".to_string(), root.to_string()];
    if args.get("all").and_then(Value::as_bool) == Some(true) {
        argv.push("--all".into());
    }
    if args.get("dry_run").and_then(Value::as_bool) == Some(true) {
        argv.push("--dry-run".into());
    }
    if args.get("lint").and_then(Value::as_bool) == Some(true) {
        argv.push("--lint".into());
    }
    if args.get("greenlight").and_then(Value::as_bool) == Some(true) {
        argv.push("--greenlight".into());
    }
    if let Some(only) = args.get("only").and_then(Value::as_str) {
        argv.push("--only".into());
        argv.push(only.into());
    }
    if let Some(inc) = args.get("include").and_then(Value::as_str) {
        argv.push("--include".into());
        argv.push(inc.into());
    }
    if let Some(exc) = args.get("exclude").and_then(Value::as_str) {
        argv.push("--exclude".into());
        argv.push(exc.into());
    }
    let (code, out) = crate::cli::run_capture(argv)?;
    if code == 2 {
        return Err(out);
    }
    Ok(if out.is_empty() { "no changes needed".to_string() } else { out })
}

fn tool_explain(args: Option<&Value>) -> Result<String, String> {
    let rule = args.and_then(|a| a.get("rule")).and_then(Value::as_str).ok_or_else(|| "missing required `rule`".to_string())?;
    let (code, out) = crate::cli::run_capture(vec!["greenlight".into(), "explain".into(), rule.into(), "--json".into()])?;
    if code != 0 {
        return Err(out);
    }
    Ok(out)
}

fn tool_rules(args: Option<&Value>) -> Result<String, String> {
    let mut argv = vec!["greenlight".to_string(), "rules".to_string(), "--json".to_string()];
    if let Some(m) = args.and_then(|a| a.get("maturity")).and_then(Value::as_str) {
        argv.push("--maturity".into());
        argv.push(m.into());
    }
    if args.and_then(|a| a.get("unported")).and_then(Value::as_bool) == Some(true) {
        argv.push("--unported".into());
    }
    let (code, out) = crate::cli::run_capture(argv)?;
    if code != 0 {
        return Err(out);
    }
    Ok(out)
}

fn ok_response(id: Value, result: Value) -> Value {
    obj([("jsonrpc", Value::Str("2.0".into())), ("id", id), ("result", result)])
}

fn error_response(id: Value, code: i64, msg: &str) -> Value {
    obj([
        ("jsonrpc", Value::Str("2.0".into())),
        ("id", id),
        ("error", obj([("code", Value::Int(code)), ("message", Value::Str(msg.into()))])),
    ])
}

/// Entry point for `greenlight mcp` over process stdin/stdout.
pub fn run_stdio() -> Result<i32, String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve(stdin.lock(), stdout.lock())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_list_and_explain_round_trip() {
        let input = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"greenlight_explain\",\"arguments\":{\"rule\":\"MagicNumber\"}}}\n",
        );
        let mut out = Vec::new();
        serve(input.as_bytes(), &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<Value> = text.lines().map(|l| json::parse(l).unwrap()).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].get("result").and_then(|r| r.get("serverInfo")).and_then(|s| s.get("name")).and_then(Value::as_str), Some("greenlight"));
        let tools = lines[1].get("result").and_then(|r| r.get("tools")).and_then(Value::as_array).unwrap();
        assert_eq!(tools.len(), 4);
        let explain = lines[2].get("result").and_then(|r| r.get("content")).and_then(Value::as_array).unwrap()[0].get("text").and_then(Value::as_str).unwrap();
        assert!(explain.contains("\"id\":\"MagicNumber\""), "{explain}");
        assert!(explain.contains("\"maturity\":\"stable\""), "{explain}");

        // Error messages from stderr are surfaced in MCP error responses (never empty).
        let err_req = json::parse("{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"greenlight_explain\",\"arguments\":{\"rule\":\"DoesNotExistRule\"}}}").unwrap();
        let err_resp = handle_request(&err_req).unwrap();
        let res = err_resp.get("result").unwrap();
        assert_eq!(res.get("isError").and_then(Value::as_bool), Some(true));
        let err_text = res.get("content").and_then(Value::as_array).unwrap()[0].get("text").and_then(Value::as_str).unwrap();
        assert!(!err_text.trim().is_empty(), "MCP error text must not be empty");
    }
}
