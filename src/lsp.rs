//! Built-in Language Server Protocol (`greenlight lsp`) server over stdio (`E2.1`).
//!
//! Serves single-file diagnostics, hover documentation, per-diagnostic `quickfix` actions, and
//! unified `source.fixAll.greenlight` actions backed by `greenlight`'s `ktlint`, Android `lint`,
//! and `Origin::Greenlight` fixers with zero crate dependencies.

use crate::baseline::Baseline;
use crate::config::Config;
use crate::engine::{Engine, Run};
use crate::json::{self, obj, Value};
use crate::rules::{Origin, Severity};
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
                                        ("hoverProvider", Value::Bool(true)),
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
            "textDocument/hover" => {
                if let Some(id) = id {
                    let hover = self.hover(params).unwrap_or(Value::Null);
                    write_message(writer, &obj([("jsonrpc", Value::Str("2.0".into())), ("id", id), ("result", hover)]))?;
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

    fn diagnose_file_run(&self, path: &Path, text: &str) -> (Engine, Run, Vec<usize>, String) {
        let root = self.root_for(path);
        let toml = root.join("greenlight.toml");
        let mut cfg = if toml.is_file() {
            Config::load(root.clone(), &toml).unwrap_or_else(|_| Config::new(root.clone()))
        } else {
            let mut c = Config::new(root.clone());
            // Without greenlight.toml, default ktlint on in interactive editor mode.
            c.ktlint_enabled = true;
            c
        };
        let baseline_path = cfg.baseline.clone();
        // Keep interactive editor checks sub-70 ms by default unless a model is already attached.
        let attached = crate::model::attach_for_run(&mut cfg);
        if cfg.classpath.is_empty() && !attached.model_file {
            cfg.types_enabled = false;
        }
        let rel = path.strip_prefix(&root).unwrap_or(path).to_string_lossy().replace('\\', "/");
        let engine = Engine::new(cfg);
        let run = engine.check_single_in_memory(&rel, text.as_bytes());
        let fresh: Vec<usize> = match &baseline_path {
            Some(p) if p.is_file() && !run.findings.is_empty() => match Baseline::load(p) {
                Ok(b) => {
                    let target_rel = rel.as_str();
                    let judged = |file: &str, _: &str| file == target_rel;
                    let active = |o: Origin, id: &str| engine.metas.iter().zip(&engine.states).any(|(m, st)| crate::rulesrc::run::origin_is(m, o) && m.id == id && st.active);
                    let targeted = |file: &str| file == target_rel;
                    let (fresh, stale) = b.diff_judging(&run, &judged, &[]);
                    b.diff_pending_judging(&run, &root, &active, fresh, stale, Some(&targeted as &dyn Fn(&str) -> bool), true).0
                }
                Err(_) => (0..run.findings.len()).collect(),
            },
            _ => (0..run.findings.len()).collect(),
        };
        (engine, run, fresh, rel)
    }

    fn diagnose_file(&self, path: &Path, text: &str) -> Vec<Value> {
        let (_engine, run, fresh, _rel) = self.diagnose_file_run(path, text);
        let mut out = Vec::with_capacity(fresh.len());
        for i in fresh {
            let f = &run.findings[i];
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

    fn hover(&self, params: Option<&Value>) -> Option<Value> {
        let uri = params?.get("textDocument")?.get("uri")?.as_str()?;
        let pos = params?.get("position")?;
        let target_line = pos.get("line")?.as_i64()? as u32 + 1;
        let path = uri_to_path(uri)?;
        let text = self.docs.get(uri).cloned().or_else(|| std::fs::read_to_string(&path).ok())?;
        let (_engine, run, fresh, _rel) = self.diagnose_file_run(&path, &text);
        let mut sections = Vec::new();
        for i in fresh {
            let f = &run.findings[i];
            if f.line != target_line {
                continue;
            }
            let m = run.metas[f.rule as usize];
            let origin = match m.origin {
                Origin::Detekt => "detekt",
                Origin::Lint => "lint",
                Origin::Ktlint => "ktlint",
                Origin::Greenlight => "greenlight",
                Origin::Custom => "custom",
            };
            let mut block = format!("**`{}`** (*{origin}* / `{}`)\n\n{}", m.id, m.set, f.msg);
            if let Some(rem) = crate::rules::own::remedy(m) {
                block.push_str(&format!("\n\n**How to fix:** {}", rem.how_to_fix));
            }
            sections.push(block);
        }
        if sections.is_empty() {
            return None;
        }
        Some(obj([(
            "contents",
            obj([("kind", Value::Str("markdown".into())), ("value", Value::Str(sections.join("\n\n---\n\n")))]),
        )]))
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
        let req_range = params.and_then(|p| p.get("range")).and_then(|r| {
            let s = r.get("start")?.get("line")?.as_i64()? as u32 + 1;
            let e = r.get("end")?.get("line")?.as_i64()? as u32 + 1;
            Some((s, e))
        });

        let (engine, run, fresh, rel) = self.diagnose_file_run(&path, &text);
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let is_kt = ext == "kt" || ext == "kts";
        let ec = crate::editorconfig::EditorConfigs::default();
        let props = is_kt.then(|| ec.props_for(&path));

        let mut actions = Vec::new();
        // 1. Per-diagnostic `quickfix` actions for diagnostics overlapping the requested range.
        if let Some((start_line, end_line)) = req_range {
            let mut seen_quickfix = std::collections::HashSet::new();
            for &i in &fresh {
                let f = &run.findings[i];
                if f.line < start_line || f.line > end_line {
                    continue;
                }
                let m = run.metas[f.rule as usize];
                if !seen_quickfix.insert((f.line, m.id)) {
                    continue;
                }
                let new_text = if m.origin == Origin::Lint {
                    crate::lintfix::fix_for(m.id).and_then(|fix| {
                        crate::lintfix::fix_file(&rel, text.as_bytes().to_vec(), &[(f.line, f.col, f.msg.as_str(), fix)])
                            .and_then(|fx| String::from_utf8(fx.output).ok())
                    })
                } else if crate::rules::own::remedy(m).is_some_and(|r| r.autofix == crate::rules::own::Autofix::Safe) {
                    run.fix_of(f).and_then(|fix| match crate::ownfix::fix_file(text.as_bytes(), &[fix]) {
                        crate::ownfix::Outcome::Fixed(fx) => String::from_utf8(fx.output).ok(),
                        _ => None,
                    })
                } else if m.origin == Origin::Ktlint && is_kt && crate::rules::ktlint::fix::has_fixer(m.id) {
                    props.as_ref().and_then(|p| {
                        let res = crate::rules::ktlint::fix::fix_source(&rel, &text, p, &[m.id.to_string()]);
                        (res.output != text).then_some(res.output)
                    })
                } else {
                    None
                };
                if let Some(new_text) = new_text {
                    if new_text != text {
                        actions.push(full_replace_action(
                            uri,
                            &text,
                            new_text,
                            &format!("Fix {} with greenlight", m.id),
                            "quickfix",
                        ));
                    }
                }
            }
        }

        // 2. Unified `source.fixAll.greenlight`: lint fixes -> own-rule safe fixes -> ktlint formatting.
        let mut cur = text.clone();
        // 2a. Android lint safe fixes.
        let lint_at: Vec<(u32, u32, &str, &crate::lintfix::Fix)> = fresh
            .iter()
            .filter_map(|&i| {
                let f = &run.findings[i];
                let m = run.metas[f.rule as usize];
                if m.origin != Origin::Lint {
                    return None;
                }
                Some((f.line, f.col, f.msg.as_str(), crate::lintfix::fix_for(m.id)?))
            })
            .collect();
        if !lint_at.is_empty() {
            if let Some(fx) = crate::lintfix::fix_file(&rel, cur.as_bytes().to_vec(), &lint_at) {
                if let Ok(s) = String::from_utf8(fx.output) {
                    cur = s;
                }
            }
        }
        // 2b. `Origin::Greenlight` safe fixes (re-check if lint modified the buffer so byte spans stay exact).
        let (own_run, own_fresh) = if cur == text {
            (None, None)
        } else {
            let (_, r2, f2, _) = self.diagnose_file_run(&path, &cur);
            (Some(r2), Some(f2))
        };
        let r_ref = own_run.as_ref().unwrap_or(&run);
        let f_ref = own_fresh.as_deref().unwrap_or(&fresh);
        let own_fixes: Vec<&crate::engine::FixEntry> = f_ref
            .iter()
            .filter_map(|&i| {
                let f = &r_ref.findings[i];
                let m = r_ref.metas[f.rule as usize];
                if crate::rules::own::remedy(m).is_none_or(|r| r.autofix != crate::rules::own::Autofix::Safe) {
                    return None;
                }
                r_ref.fix_of(f)
            })
            .collect();
        if !own_fixes.is_empty() {
            if let crate::ownfix::Outcome::Fixed(fx) = crate::ownfix::fix_file(cur.as_bytes(), &own_fixes) {
                if let Ok(s) = String::from_utf8(fx.output) {
                    cur = s;
                }
            }
        }
        // 2c. ktlint formatting (only if ktlint is enabled for this project).
        if is_kt && engine.cfg.ktlint_enabled {
            if let Some(p) = &props {
                let res = crate::rules::ktlint::fix::fix_source(&rel, &cur, p, &[]);
                if res.changed {
                    cur = res.output;
                }
            }
        }

        if cur != text {
            actions.push(full_replace_action(
                uri,
                &text,
                cur,
                "Fix all auto-fixable issues with greenlight",
                "source.fixAll.greenlight",
            ));
        }
        actions
    }
}

fn full_replace_action(uri: &str, old_text: &str, new_text: String, title: &str, kind: &str) -> Value {
    let (end_line, end_char) = end_position(old_text);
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
    obj([
        ("title", Value::Str(title.into())),
        ("kind", Value::Str(kind.into())),
        ("edit", obj([("changes", Value::Object(changes))])),
    ])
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
    let mut raw = Vec::with_capacity(rest.len());
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    raw.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        raw.push(bytes[i]);
        i += 1;
    }
    let mut decoded = String::from_utf8(raw).ok()?;
    // Handle Windows file URIs (`file:///C:/dir/File.kt` -> `C:/dir/File.kt`).
    let db = decoded.as_bytes();
    if db.len() >= 3 && db[0] == b'/' && db[1].is_ascii_alphabetic() && db[2] == b':' {
        decoded.remove(0);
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
    fn uri_to_path_decodes_utf8_and_windows_drive_uris() {
        assert_eq!(uri_to_path("file:///tmp/caf%C3%A9/Test%20File.kt"), Some(PathBuf::from("/tmp/café/Test File.kt")));
        assert_eq!(uri_to_path("file:///C:/Users/dev/App.kt"), Some(PathBuf::from("C:/Users/dev/App.kt")));
        assert_eq!(uri_to_path("file:///c%3A/Users/dev/App.kt"), Some(PathBuf::from("c:/Users/dev/App.kt")));
    }

    #[test]
    fn lsp_initialize_diagnostics_hover_and_code_action_round_trip() {
        let dir = std::env::temp_dir().join(format!("greenlight-lsp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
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
            (
                "params",
                obj([
                    ("textDocument", obj([("uri", Value::Str(uri.clone()))])),
                    (
                        "range",
                        obj([
                            ("start", obj([("line", Value::Int(3)), ("character", Value::Int(0))])),
                            ("end", obj([("line", Value::Int(3)), ("character", Value::Int(15))])),
                        ]),
                    ),
                ]),
            ),
        ])));
        input.push_str(&frame(&obj([
            ("jsonrpc", Value::Str("2.0".into())),
            ("id", Value::Int(3)),
            ("method", Value::Str("textDocument/hover".into())),
            (
                "params",
                obj([
                    ("textDocument", obj([("uri", Value::Str(uri.clone()))])),
                    ("position", obj([("line", Value::Int(3)), ("character", Value::Int(14))])),
                ]),
            ),
        ])));
        input.push_str(&frame(&obj([
            ("jsonrpc", Value::Str("2.0".into())),
            ("id", Value::Int(4)),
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
        assert!(msgs.len() >= 5, "expected init + diagnostics + codeAction + hover + shutdown, got {}", msgs.len());
        let diag_msg = msgs.iter().find(|m| m.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics")).unwrap();
        let diags = diag_msg.get("params").and_then(|p| p.get("diagnostics")).and_then(Value::as_array).unwrap();
        assert!(!diags.is_empty(), "expected non-empty diagnostics for bad Kotlin file");
        // codeAction returns both per-diagnostic quickfix(es) and source.fixAll.greenlight.
        let action_msg = msgs.iter().find(|m| m.get("id").and_then(Value::as_i64) == Some(2)).unwrap();
        let actions = action_msg.get("result").and_then(Value::as_array).unwrap();
        assert!(actions.iter().any(|a| a.get("kind").and_then(Value::as_str) == Some("quickfix")), "expected quickfix action: {actions:?}");
        let fix_all = actions.iter().find(|a| a.get("kind").and_then(Value::as_str) == Some("source.fixAll.greenlight")).unwrap();
        let new_text = fix_all
            .get("edit")
            .and_then(|e| e.get("changes"))
            .and_then(|c| c.get(&uri))
            .and_then(Value::as_array)
            .unwrap()[0]
            .get("newText")
            .and_then(Value::as_str)
            .unwrap();
        assert_eq!(new_text, "package p\n\nfun f(a: Int) {\n    val x = 1\n}\n");
        // Hover returns rule markdown.
        let hover_msg = msgs.iter().find(|m| m.get("id").and_then(Value::as_i64) == Some(3)).unwrap();
        let hover_val = hover_msg.get("result").and_then(|r| r.get("contents")).and_then(|c| c.get("value")).and_then(Value::as_str).unwrap();
        assert!(hover_val.contains("no-semi") || hover_val.contains("no-trailing-spaces"), "{hover_val}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lsp_xml_skips_project_wide_unused_resources_and_offers_lint_quickfix() {
        let dir = std::env::temp_dir().join(format!("greenlight-lsp-xml-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app/src/main/res/values")).unwrap();
        std::fs::create_dir_all(dir.join("app/src/main/res/layout")).unwrap();
        let strings_xml = dir.join("app/src/main/res/values/strings.xml");
        let strings_body = "<resources>\n    <string name=\"app_name\">Demo</string>\n</resources>\n";
        std::fs::write(&strings_xml, strings_body).unwrap();
        let server = Server::new(Some(dir.clone()));
        let diags = server.diagnose_file(&strings_xml, strings_body);
        assert!(
            !diags.iter().any(|d| d.get("code").and_then(Value::as_str) == Some("UnusedResources")),
            "single-file LSP must not report project-wide UnusedResources: {diags:?}"
        );

        // XML lint quickfix (DisableBaselineAlignment) is returned via LSP codeAction.
        let layout_xml = dir.join("app/src/main/res/layout/main.xml");
        let layout_body = concat!(
            "<LinearLayout xmlns:android=\"http://schemas.android.com/apk/res/android\"\n",
            "    android:layout_width=\"match_parent\"\n",
            "    android:layout_height=\"wrap_content\"\n",
            "    android:orientation=\"horizontal\">\n",
            "    <LinearLayout\n",
            "        android:layout_width=\"0dp\"\n",
            "        android:layout_height=\"wrap_content\"\n",
            "        android:layout_weight=\"1\" />\n",
            "</LinearLayout>\n",
        );
        std::fs::write(&layout_xml, layout_body).unwrap();
        let layout_uri = format!("file://{}", layout_xml.display());
        let actions = server.code_actions(Some(&obj([
            ("textDocument", obj([("uri", Value::Str(layout_uri.clone()))])),
            (
                "range",
                obj([
                    ("start", obj([("line", Value::Int(0)), ("character", Value::Int(0))])),
                    ("end", obj([("line", Value::Int(0)), ("character", Value::Int(10))])),
                ]),
            ),
        ])));
        assert!(
            actions.iter().any(|a| a.get("title").and_then(Value::as_str) == Some("Fix DisableBaselineAlignment with greenlight")),
            "expected DisableBaselineAlignment quickfix in LSP: {actions:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lsp_honors_greenlight_toml_ktlint_off_and_baseline() {
        let dir = std::env::temp_dir().join(format!("greenlight-lsp-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("greenlight.toml"), "baseline = \"greenlight-baseline.json\"\n[ktlint]\nenabled = false\n").unwrap();
        let file = dir.join("src/A.kt");
        let body = "package p\n\nfun f() { val x = 1; }\n";
        std::fs::write(&file, body).unwrap();
        let server = Server::new(Some(dir.clone()));
        let diags = server.diagnose_file(&file, body);
        assert!(
            !diags.iter().any(|d| d.get("code").and_then(Value::as_str).is_some_and(|c| c.starts_with("standard:"))),
            "LSP must honor [ktlint] enabled = false: {diags:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
