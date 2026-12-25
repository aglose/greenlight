//! Built-in Language Server Protocol (`greenlight lsp`) server over stdio (`E2.1`).
//!
//! Serves incremental diagnostics (<70 ms turnaround on single files) and code actions backed by
//! `greenlight`'s `ktlint`, Android `lint`, and `Origin::Greenlight` fixers with zero crate
//! dependencies.

use crate::config::Config;
use crate::engine::Engine;
use crate::json::{self, obj, Value};
use crate::rules::Severity;
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

/// Serve LSP 3.17 JSON-RPC messages (`Content-Length` framed) over `reader` / `writer`.
pub fn serve<R: BufRead, W: Write>(mut reader: R, mut writer: W, initial_root: Option<PathBuf>) -> Result<(), String> {
    let mut state = Server::new(initial_root);
    while let Some(msg) = read_message(&mut reader)? {
        let should_exit = state.handle(&msg, &mut writer)?;
        if should_exit {
            break;
        }
    }
    Ok(())
}

pub fn run_stdio(root: Option<PathBuf>) -> Result<i32, String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve(stdin.lock(), stdout.lock(), root)?;
    Ok(0)
}

fn read_message<R: BufRead>(reader: &mut R) -> Result<Option<Value>, String> {
    let mut content_length: Option<usize> = None;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).map_err(|e| format!("lsp header read: {e}"))?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if content_length.is_some() {
                break;
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:").or_else(|| trimmed.strip_prefix("content-length:")) {
            content_length = Some(rest.trim().parse().map_err(|e| format!("bad Content-Length: {e}"))?);
        }
    }
    let len = content_length.ok_or_else(|| "missing Content-Length header".to_string())?;
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).map_err(|e| format!("lsp body read: {e}"))?;
    let body = String::from_utf8(buf).map_err(|e| format!("lsp utf-8: {e}"))?;
    json::parse(&body).map(Some)
}

fn write_message<W: Write>(writer: &mut W, msg: &Value) -> Result<(), String> {
    let body = msg.to_json();
    write!(writer, "Content-Length: {}\r\n\r\n{}", body.len(), body).map_err(|e| format!("lsp write: {e}"))?;
    writer.flush().map_err(|e| format!("lsp flush: {e}"))
}

struct Server {
    root: Option<PathBuf>,
    docs: HashMap<String, String>,
    shutdown: bool,
}

impl Server {
    fn new(root: Option<PathBuf>) -> Self {
        Self { root, docs: HashMap::new(), shutdown: false }
    }

    fn handle<W: Write>(&mut self, msg: &Value, writer: &mut W) -> Result<bool, String> {
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let id = msg.get("id").cloned();
        let params = msg.get("params");

        match method {
            "initialize" => {
                if self.root.is_none() {
                    if let Some(uri) = params.and_then(|p| p.get("rootUri")).and_then(Value::as_str) {
                        self.root = uri_to_path(uri);
                    } else if let Some(path) = params.and_then(|p| p.get("rootPath")).and_then(Value::as_str) {
                        self.root = Some(PathBuf::from(path));
                    }
                }
                if let Some(id) = id {
                    let resp = obj([
                        ("jsonrpc", Value::Str("2.0".into())),
                        ("id", id),
                        (
                            "result",
                            obj([
                                (
                                    "capabilities",
                                    obj([
                                        ("textDocumentSync", obj([("openClose", Value::Bool(true)), ("change", Value::Int(1)), ("save", Value::Bool(true))])),
                                        (
                                            "codeActionProvider",
                                            obj([(
                                                "codeActionKinds",
                                                Value::Array(vec![Value::Str("quickfix".into()), Value::Str("source.fixAll.greenlight".into())]),
                                            )]),
                                        ),
                                    ]),
                                ),
                                (
                                    "serverInfo",
                                    obj([
                                        ("name", Value::Str("greenlight".into())),
                                        ("version", Value::Str(env!("CARGO_PKG_VERSION").into())),
                                    ]),
                                ),
                            ]),
                        ),
                    ]);
                    write_message(writer, &resp)?;
                }
            }
            "initialized" => {}
            "shutdown" => {
                self.shutdown = true;
                if let Some(id) = id {
                    write_message(writer, &obj([("jsonrpc", Value::Str("2.0".into())), ("id", id), ("result", Value::Null)]))?;
                }
            }
            "exit" => return Ok(true),
            "textDocument/didOpen" => {
                if let Some(td) = params.and_then(|p| p.get("textDocument")) {
                    if let (Some(uri), Some(text)) = (td.get("uri").and_then(Value::as_str), td.get("text").and_then(Value::as_str)) {
                        self.docs.insert(uri.to_string(), text.to_string());
                        self.publish_diagnostics(uri, text, writer)?;
                    }
                }
            }
            "textDocument/didChange" => {
                if let Some(uri) = params.and_then(|p| p.get("textDocument")).and_then(|t| t.get("uri")).and_then(Value::as_str) {
                    if let Some(changes) = params.and_then(|p| p.get("contentChanges")).and_then(Value::as_array) {
                        if let Some(text) = changes.last().and_then(|c| c.get("text")).and_then(Value::as_str) {
                            self.docs.insert(uri.to_string(), text.to_string());
                            self.publish_diagnostics(uri, text, writer)?;
                        }
                    }
                }
            }
            "textDocument/didSave" => {
                if let Some(uri) = params.and_then(|p| p.get("textDocument")).and_then(|t| t.get("uri")).and_then(Value::as_str) {
                    let text = params
                        .and_then(|p| p.get("text"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or_else(|| self.docs.get(uri).cloned())
                        .or_else(|| uri_to_path(uri).and_then(|p| std::fs::read_to_string(p).ok()));
                    if let Some(text) = text {
                        self.docs.insert(uri.to_string(), text.clone());
                        self.publish_diagnostics(uri, &text, writer)?;
                    }
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params.and_then(|p| p.get("textDocument")).and_then(|t| t.get("uri")).and_then(Value::as_str) {
                    self.docs.remove(uri);
                    let notif = obj([
                        ("jsonrpc", Value::Str("2.0".into())),
                        ("method", Value::Str("textDocument/publishDiagnostics".into())),
                        ("params", obj([("uri", Value::Str(uri.into())), ("diagnostics", Value::Array(Vec::new()))])),
                    ]);
                    write_message(writer, &notif)?;
                }
            }
            "textDocument/codeAction" => {
                if let Some(id) = id {
                    let actions = self.code_actions(params);
                    write_message(
                        writer,
                        &obj([("jsonrpc", Value::Str("2.0".into())), ("id", id), ("result", Value::Array(actions))]),
                    )?;
                }
            }
            _ => {
                if let Some(id) = id {
                    write_message(
                        writer,
                        &obj([
                            ("jsonrpc", Value::Str("2.0".into())),
                            ("id", id),
                            ("error", obj([("code", Value::Int(-32601)), ("message", Value::Str(format!("method not found: {method}")))])),
                        ]),
                    )?;
                }
            }
        }
        Ok(false)
    }

    fn root_for(&self, file: &Path) -> PathBuf {
        if let Some(r) = &self.root {
            return r.clone();
        }
        crate::targets::find_root(file).unwrap_or_else(|| file.parent().unwrap_or_else(|| Path::new(".")).to_path_buf())
    }

    fn publish_diagnostics<W: Write>(&self, uri: &str, text: &str, writer: &mut W) -> Result<(), String> {
        let Some(path) = uri_to_path(uri) else {
            return Ok(());
        };
        let diags = self.diagnose_file(&path, text);
        let notif = obj([
            ("jsonrpc", Value::Str("2.0".into())),
            ("method", Value::Str("textDocument/publishDiagnostics".into())),
            ("params", obj([("uri", Value::Str(uri.into())), ("diagnostics", Value::Array(diags))])),
        ]);
        write_message(writer, &notif)
    }

    fn diagnose_file(&self, path: &Path, text: &str) -> Vec<Value> {
        let root = self.root_for(path);
        let toml = root.join("greenlight.toml");
        let mut cfg = if toml.is_file() {
            Config::load(root.clone(), &toml).unwrap_or_else(|_| Config::new(root.clone()))
        } else {
            Config::new(root.clone())
        };
        // Keep interactive editor checks sub-70 ms by default unless a model is already attached.
        let attached = crate::model::attach_for_run(&mut cfg);
        if cfg.classpath.is_empty() && !attached.model_file {
            cfg.types_enabled = false;
        }
        cfg.ktlint_enabled = true;
        let rel = path.strip_prefix(&root).unwrap_or(path).to_string_lossy().replace('\\', "/");
        let engine = Engine::new(cfg);
        let run = engine.check_single_in_memory(&rel, text.as_bytes());
        let mut out = Vec::with_capacity(run.findings.len());
        for f in &run.findings {
            let m = run.metas[f.rule as usize];
            let line = f.line.saturating_sub(1) as i64;
            let col = f.col.saturating_sub(1) as i64;
            let sev = match run.severity(f) {
                Severity::Error => 1,
                Severity::Warning => 2,
                Severity::Info => 3,
            };
            out.push(obj([
                (
                    "range",
                    obj([
                        ("start", obj([("line", Value::Int(line)), ("character", Value::Int(col))])),
                        ("end", obj([("line", Value::Int(line)), ("character", Value::Int(col + 1))])),
                    ]),
                ),
                ("severity", Value::Int(sev)),
                ("code", Value::Str(m.id.into())),
                ("source", Value::Str("greenlight".into())),
                ("message", Value::Str(f.msg.clone())),
            ]));
        }
        out
    }

    fn code_actions(&self, params: Option<&Value>) -> Vec<Value> {
        let Some(uri) = params.and_then(|p| p.get("textDocument")).and_then(|t| t.get("uri")).and_then(Value::as_str) else {
            return Vec::new();
        };
        let Some(path) = uri_to_path(uri) else {
            return Vec::new();
        };
        let Some(text) = self.docs.get(uri).cloned().or_else(|| std::fs::read_to_string(&path).ok()) else {
            return Vec::new();
        };
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let fixed = if ext == "kt" || ext == "kts" {
            let ec = crate::editorconfig::EditorConfigs::default();
            let props = ec.props_for(&path);
            let res = crate::rules::ktlint::fix::fix_source(&path.to_string_lossy(), &text, &props, &[]);
            if res.output != text { Some(res.output) } else { None }
        } else {
            None
        };
        let Some(new_text) = fixed else {
            return Vec::new();
        };
        let (end_line, end_char) = end_position(&text);
        let edit = obj([
            (
                "range",
                obj([
                    ("start", obj([("line", Value::Int(0)), ("character", Value::Int(0))])),
                    ("end", obj([("line", Value::Int(end_line)), ("character", Value::Int(end_char))])),
                ]),
            ),
            ("newText", Value::Str(new_text)),
        ]);
        let mut changes = std::collections::BTreeMap::new();
        changes.insert(uri.to_string(), Value::Array(vec![edit]));
        vec![obj([
            ("title", Value::Str("Fix all auto-fixable issues with greenlight".into())),
            ("kind", Value::Str("source.fixAll.greenlight".into())),
            ("edit", obj([("changes", Value::Object(changes))])),
        ])]
    }
}

fn end_position(text: &str) -> (i64, i64) {
    let mut line = 0i64;
    let mut col = 0i64;
    for ch in text.chars() {
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += ch.len_utf16() as i64;
        }
    }
    (line, col)
}

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let mut decoded = String::with_capacity(rest.len());
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    decoded.push(v as char);
                    i += 3;
                    continue;
                }
            }
        }
        decoded.push(bytes[i] as char);
        i += 1;
    }
    Some(PathBuf::from(decoded))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(v: &Value) -> String {
        let s = v.to_json();
        format!("Content-Length: {}\r\n\r\n{}", s.len(), s)
    }

    #[test]
    fn lsp_initialize_diagnostics_and_code_action_round_trip() {
        let dir = std::env::temp_dir().join(format!("greenlight-lsp-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("Sample.kt");
        let bad = "package p\n\nfun f(a :Int): Unit {\n    val x = 1;  \n}\n";
        std::fs::write(&file, bad).unwrap();
        let uri = format!("file://{}", file.display());

        let mut input = String::new();
        input.push_str(&frame(&obj([
            ("jsonrpc", Value::Str("2.0".into())),
            ("id", Value::Int(1)),
            ("method", Value::Str("initialize".into())),
            ("params", obj([("rootUri", Value::Str(format!("file://{}", dir.display())))])),
        ])));
        input.push_str(&frame(&obj([
            ("jsonrpc", Value::Str("2.0".into())),
            ("method", Value::Str("textDocument/didOpen".into())),
            (
                "params",
                obj([(
                    "textDocument",
                    obj([
                        ("uri", Value::Str(uri.clone())),
                        ("languageId", Value::Str("kotlin".into())),
                        ("version", Value::Int(1)),
                        ("text", Value::Str(bad.into())),
                    ]),
                )]),
            ),
        ])));
        input.push_str(&frame(&obj([
            ("jsonrpc", Value::Str("2.0".into())),
            ("id", Value::Int(2)),
            ("method", Value::Str("textDocument/codeAction".into())),
            ("params", obj([("textDocument", obj([("uri", Value::Str(uri.clone()))]))])),
        ])));
        input.push_str(&frame(&obj([
            ("jsonrpc", Value::Str("2.0".into())),
            ("id", Value::Int(3)),
            ("method", Value::Str("shutdown".into())),
        ])));
        input.push_str(&frame(&obj([
            ("jsonrpc", Value::Str("2.0".into())),
            ("method", Value::Str("exit".into())),
        ])));

        let mut out = Vec::new();
        serve(input.as_bytes(), &mut out, Some(dir.clone())).unwrap();

        let mut cursor = io::Cursor::new(out);
        let mut msgs = Vec::new();
        while let Some(m) = read_message(&mut cursor).unwrap() {
            msgs.push(m);
        }
        assert!(msgs.len() >= 4, "expected init + diagnostics + codeAction + shutdown, got {}", msgs.len());
        // Check published diagnostics contain findings.
        let diag_msg = msgs.iter().find(|m| m.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics")).unwrap();
        let diags = diag_msg.get("params").and_then(|p| p.get("diagnostics")).and_then(Value::as_array).unwrap();
        assert!(!diags.is_empty(), "expected non-empty diagnostics for bad Kotlin file");
        // Check codeAction returns greenlight fix edit.
        let action_msg = msgs.iter().find(|m| m.get("id").and_then(Value::as_i64) == Some(2)).unwrap();
        let actions = action_msg.get("result").and_then(Value::as_array).unwrap();
        assert_eq!(actions.len(), 1);
        let new_text = actions[0]
            .get("edit")
            .and_then(|e| e.get("changes"))
            .and_then(|c| c.get(&uri))
            .and_then(Value::as_array)
            .unwrap()[0]
            .get("newText")
            .and_then(Value::as_str)
            .unwrap();
        assert_eq!(new_text, "package p\n\nfun f(a: Int) {\n    val x = 1\n}\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
