//! lint's `AppLinksAutoVerifyDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/AppLinksAutoVerifyDetector.kt`.
//! Issues:
//! - AppLinksAutoVerify: App Links Auto Verification Failure
//!
//! For a manifest that contains at least one `<intent-filter android:autoVerify="true">`, the
//! detector inspects every `<intent-filter>` in the manifest that declares both
//! `android.intent.action.VIEW` and `android.intent.category.BROWSABLE`, builds
//! `<scheme>://<host>/.well-known/assetlinks.json` for every `http`/`https` `<data>` pair, and
//! verifies each host's Digital Asset Links response against the project's package name.
//!
//! # Offline gating (no automatic network)
//!
//! `greenlight` never makes automatic network requests. `AppLinksAutoVerify` is off by default
//! (matching lint's `enabledByDefault = false`) and is additionally gated on an explicit response
//! snapshot file configured via a per-rule `lint.xml` option:
//!
//! ```xml
//! <lint>
//!     <issue id="AppLinksAutoVerify">
//!         <option name="responses" value="assetlinks-responses.json" />
//!     </issue>
//! </lint>
//! ```
//!
//! Relative paths resolve against the project root. When the `responses` option is absent (the
//! default), the check registers no XML, Gradle, project, or model hooks and adds zero work to
//! runs. When configured, only hosts with explicit entries in the responses file are judged;
//! unlisted hosts stay silent.
//!
//! # Responses file format
//!
//! A JSON object mapping either `<scheme>://<host>/.well-known/assetlinks.json` or
//! `<scheme>://<host>` (exact full URL takes precedence) to either:
//!
//! - An object with HTTP response fields:
//!   - `"status"`: HTTP status integer (e.g. `200`, `301`, `302`, `404`, `500`, `201`, `204`,
//!     `303`, `307`) or a negative lint status sentinel (`-1` .. `-6`).
//!   - `"body"`: raw response body string (parsed as JSON, matching Gson's `JsonParser`).
//!   - `"json"`: pre-parsed JSON value (alternative to `"body"`).
//!   - `"location"`: redirect target URL for `301`/`302` responses (followed up to 3 hops,
//!     stopping on self-redirect, missing target, or hop limit, matching lint).
//!   - `"error"`: explicit transport/parse failure (`"connect_fail"`, `"malformed_url"`,
//!     `"unknown_host"`, `"not_found"`, `"wrong_json_syntax"`, `"json_parse_fail"`, or `"null"`).
//!   - `"raw_status"`: optional boolean (default `false`); when `true`, skips Java
//!     `HttpURLConnection.getInputStream()` exception mapping (`404`/`410` → not found, other
//!     `>= 400` → connect fail) and passes the HTTP code directly to lint's fallback branch.
//! - Or a JSON array directly, as shorthand for `{"status": 200, "json": [...]}`.

use super::relative_class_attribute::{module_namespace, note_namespace};
use crate::rules::prelude::*;
use std::collections::HashMap;
use std::path::PathBuf;

pub const IMPLEMENTED: bool = true;

pub static APP_LINKS_AUTO_VERIFY: RuleMeta = RuleMeta {
    id: "AppLinksAutoVerify",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &["AppLinksAutoVerifyError", "AppLinksAutoVerifyWarning"],
};

pub static ISSUES: &[&RuleMeta] = &[&APP_LINKS_AUTO_VERIFY];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// Per-rule `lint.xml` `<option>` name pointing to the offline response snapshot file.
pub const RESPONSES_OPTION: &str = "responses";

const JSON_RELATIVE_PATH: &str = "/.well-known/assetlinks.json";
const ACTION_VIEW: &[u8] = b"android.intent.action.VIEW";
const CATEGORY_BROWSABLE: &[u8] = b"android.intent.category.BROWSABLE";

const STATUS_HTTP_CONNECT_FAIL: i32 = -1;
const STATUS_MALFORMED_URL: i32 = -2;
const STATUS_UNKNOWN_HOST: i32 = -3;
const STATUS_NOT_FOUND: i32 = -4;
const STATUS_WRONG_JSON_SYNTAX: i32 = -5;
const STATUS_JSON_PARSE_FAIL: i32 = -6;

const MAX_REDIRECTS: u32 = 3;

/// One `(scheme, host)` pair collected from a VIEW + BROWSABLE `<intent-filter>` of a manifest
/// that has at least one `android:autoVerify="true"` filter.
/// - `a`: scheme (`http` or `https`)
/// - `b`: `android:host` attribute value (raw DOM value, including `${...}` placeholders)
/// - `c`: `<manifest package="...">` attribute value (empty if absent)
/// - `n`: sequence counter within the manifest so later occurrences overwrite earlier ones
const HOST_ENTRY: u16 = 1;

#[derive(Default)]
pub struct Check {
    responses_path: Option<PathBuf>,
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.responses_path = cfg
            .lint_option(APP_LINKS_AUTO_VERIFY.id, RESPONSES_OPTION)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        if self.responses_path.is_some() {
            &[XmlKind::Manifest]
        } else {
            &[]
        }
    }

    fn wants_xml_file(&self) -> bool {
        self.responses_path.is_some()
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        if self.responses_path.is_none() || f.kind != XmlKind::Manifest || !out.is_enabled(&APP_LINKS_AUTO_VERIFY) {
            return;
        }
        let Some(root) = f.root() else { return };

        let mut intents = Vec::new();
        collect_intent_filters(f, root, &mut intents);
        if !need_auto_verification(f, &intents) {
            return;
        }

        let manifest_pkg = f.attr(root, b"package").map(|a| f.value(a));
        let pkg_bytes = manifest_pkg.as_deref().unwrap_or(b"");

        let mut seq = 0u64;
        for intent in intents {
            if !has_named_sub_tag(f, intent, b"action", ACTION_VIEW)
                || !has_named_sub_tag(f, intent, b"category", CATEGORY_BROWSABLE)
            {
                continue;
            }
            let mut data_elems = Vec::new();
            collect_descendants_by_tag(f, intent, b"data", &mut data_elems);

            let mut schemes: Vec<&'static [u8]> = Vec::new();
            let mut hosts: Vec<(u32, &Attr)> = Vec::new();
            for data in data_elems {
                if let Some(a) = f.attr_uri(data, ANDROID_URI, b"scheme") {
                    match &*f.value(a) {
                        b"http" => schemes.push(b"http"),
                        b"https" => schemes.push(b"https"),
                        _ => {}
                    }
                }
                if let Some(a) = f.attr_uri(data, ANDROID_URI, b"host") {
                    hosts.push((data, a));
                }
            }

            for &scheme in &schemes {
                for &(data_elem, host_attr) in &hosts {
                    let host_val = f.value(host_attr);
                    out.fact(HOST_ENTRY, data_elem, host_attr.name_start, scheme, &host_val, pkg_bytes, seq);
                    seq += 1;
                }
            }
        }
    }

    fn gradle_kinds(&self) -> &'static [K] {
        if self.responses_path.is_some() {
            &[K::Binary]
        } else {
            &[]
        }
    }

    fn gradle_node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        if self.responses_path.is_some() {
            note_namespace(f, n, out);
        }
    }

    fn wants_project(&self) -> bool {
        self.responses_path.is_some()
    }

    fn wants_model(&self) -> bool {
        self.responses_path.is_some()
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let Some(ref configured) = self.responses_path else { return };
        if !out.is_enabled(&APP_LINKS_AUTO_VERIFY) {
            return;
        }
        let entries = p.own(HOST_ENTRY);
        if entries.is_empty() {
            return;
        }

        let path = if configured.is_absolute() {
            configured.clone()
        } else {
            p.root.join(configured)
        };
        let Ok(raw) = std::fs::read_to_string(&path) else { return };
        let Some(responses) = parse_responses_file(&raw) else { return };
        if responses.is_empty() {
            return;
        }

        // Group facts by manifest file (`visitDocument` runs per manifest document).
        let mut by_file: Vec<(u32, Vec<&Fact>)> = Vec::new();
        for fact in entries {
            if let Some(last) = by_file.last_mut() {
                if last.0 == fact.file {
                    last.1.push(fact);
                    continue;
                }
            }
            by_file.push((fact.file, vec![fact]));
        }

        for (file, mut facts) in by_file {
            // Replay in exact document/filter loop order so later `<data>` entries overwrite
            // earlier ones for the same `<scheme>://<host>` key (`mJsonHost.putAll(...)`).
            facts.sort_by_key(|f| f.n);

            let module = p.module(file);
            let manifest_pkg = facts.first().map(|f| p.str(f.c)).unwrap_or("");
            let package_name = resolve_package(p, module, manifest_pkg);

            let mut host_map: HashMap<String, &Fact> = HashMap::new();
            for fact in facts {
                let scheme = p.str(fact.a);
                let raw_host = p.str(fact.b);
                let resolved_host: String = if raw_host.starts_with("${") {
                    match resolve_placeholder(p, module, raw_host) {
                        Some(v) => v,
                        None => continue,
                    }
                } else {
                    raw_host.to_string()
                };
                let key = format!("{scheme}://{resolved_host}");
                host_map.insert(key, fact);
            }

            // Emit in deterministic order (file offset, then key).
            let mut items: Vec<(String, &Fact)> = host_map.into_iter().collect();
            items.sort_by(|(ka, fa), (kb, fb)| (fa.off, fa.n, ka).cmp(&(fb.off, fb.n, kb)));

            for (key, fact) in items {
                let json_path = format!("{key}{JSON_RELATIVE_PATH}");
                let Some(result) = eval_response(&responses, &json_path, Some(&key), 0) else {
                    continue;
                };
                report_result(out, fact, &key, &json_path, package_name, &result);
            }
        }
    }
}

fn report_result(
    out: &mut ProjectSink,
    fact: &Fact,
    key: &str,
    json_path: &str,
    package_name: Option<&str>,
    result: &HttpResult,
) {
    match result.status {
        200 => {
            let packages = result.json.as_ref().map(get_package_names_from_json).unwrap_or_default();
            let matched = package_name.is_some_and(|pkg| packages.iter().any(|p| p == pkg));
            if !matched {
                out.report_with(
                    &APP_LINKS_AUTO_VERIFY,
                    fact,
                    Some(Severity::Error),
                    format!(
                        "This host does not support app links to your app. Checks the Digital Asset Links JSON file: {json_path}"
                    ),
                );
            }
        }
        STATUS_HTTP_CONNECT_FAIL => {
            out.report_with(
                &APP_LINKS_AUTO_VERIFY,
                fact,
                Some(Severity::Warning),
                format!("Connection to Digital Asset Links JSON file {json_path} fails"),
            );
        }
        STATUS_MALFORMED_URL => {
            out.report_with(
                &APP_LINKS_AUTO_VERIFY,
                fact,
                Some(Severity::Error),
                format!("Malformed URL of Digital Asset Links JSON file: {json_path}. An unknown protocol is specified"),
            );
        }
        STATUS_UNKNOWN_HOST => {
            out.report_with(
                &APP_LINKS_AUTO_VERIFY,
                fact,
                Some(Severity::Warning),
                format!("Unknown host: {key}. Check if the host exists, and check your network connection"),
            );
        }
        STATUS_NOT_FOUND => {
            out.report_with(
                &APP_LINKS_AUTO_VERIFY,
                fact,
                Some(Severity::Error),
                format!("Digital Asset Links JSON file {json_path} is not found on the host"),
            );
        }
        STATUS_WRONG_JSON_SYNTAX => {
            out.report_with(
                &APP_LINKS_AUTO_VERIFY,
                fact,
                Some(Severity::Error),
                format!("{json_path} has incorrect JSON syntax"),
            );
        }
        STATUS_JSON_PARSE_FAIL => {
            out.report_with(
                &APP_LINKS_AUTO_VERIFY,
                fact,
                Some(Severity::Error),
                format!("Parsing JSON file {json_path} fails"),
            );
        }
        301 | 302 => {}
        other => {
            out.report_with(
                &APP_LINKS_AUTO_VERIFY,
                fact,
                Some(Severity::Warning),
                format!("HTTP request for Digital Asset Links JSON file {json_path} fails. HTTP response code: {other}"),
            );
        }
    }
}

// --- Manifest DOM helpers (matching AppLinksAutoVerifyDetector.Companion) ---------------------

/// `getTags(root, "intent-filter")`: case-insensitive tag match; stops descending into a match.
fn collect_intent_filters(f: &XmlFile, e: u32, out: &mut Vec<u32>) {
    if f.name(e).eq_ignore_ascii_case(b"intent-filter") {
        out.push(e);
    } else {
        for c in f.children(e) {
            collect_intent_filters(f, c, out);
        }
    }
}

/// `needAutoVerification(intents)`: true if any `<intent-filter>` has `android:autoVerify="true"`.
fn need_auto_verification(f: &XmlFile, intents: &[u32]) -> bool {
    intents.iter().any(|&intent| {
        f.attr_uri(intent, ANDROID_URI, b"autoVerify")
            .is_some_and(|a| &*f.value(a) == b"true")
    })
}

/// `hasNamedSubTag(parent, tag, name)`: W3C DOM `getElementsByTagName(tag)` (exact tag name,
/// any descendant) checking `android:name == expected_name`.
fn has_named_sub_tag(f: &XmlFile, parent: u32, tag: &[u8], expected_name: &[u8]) -> bool {
    let mut elems = Vec::new();
    collect_descendants_by_tag(f, parent, tag, &mut elems);
    elems.into_iter().any(|e| {
        f.attr_uri(e, ANDROID_URI, b"name")
            .is_some_and(|a| &*f.value(a) == expected_name)
    })
}

fn collect_descendants_by_tag(f: &XmlFile, parent: u32, tag: &[u8], out: &mut Vec<u32>) {
    for c in f.children(parent) {
        if f.name(c) == tag {
            out.push(c);
        }
        collect_descendants_by_tag(f, c, tag, out);
    }
}

/// `context.project.package`: Gradle `namespace` when known, else `<manifest package="...">`.
fn resolve_package<'a>(p: &'a Project, module: u32, manifest_pkg: &'a str) -> Option<&'a str> {
    if module != u32::MAX {
        if let Some(ns) = module_namespace(p, module) {
            if !ns.is_empty() {
                if let Ok(s) = std::str::from_utf8(ns) {
                    return Some(s);
                }
            }
        }
    }
    (!manifest_pkg.is_empty()).then_some(manifest_pkg)
}

/// `resolvePlaceHolder`: looks up `host.substring(2, host.length - 1)` in the Gradle variant's
/// `manifestPlaceholders`. In non-Gradle (CLI) layouts `buildVariant` is null and this returns `None`.
fn resolve_placeholder(p: &Project, module: u32, host: &str) -> Option<String> {
    if module == u32::MAX || host.len() < 3 || !host.starts_with("${") {
        return None;
    }
    let key = &host[2..host.len() - 1];
    let model = p.model.as_deref()?;
    let dir = p.modules.get(module as usize)?;
    let mm = model.find_module(dir)?;
    if let Some(ph) = mm.placeholders.iter().find(|ph| ph.name == key && ph.scope == "buildType:debug") {
        return Some(ph.value.clone());
    }
    if let Some(v) = mm.placeholder(key) {
        return Some(v.to_string());
    }
    let mut first: Option<&str> = None;
    for ph in &mm.placeholders {
        if ph.name == key {
            match first {
                None => first = Some(ph.value.as_str()),
                Some(v) if v != ph.value.as_str() => return None,
                Some(_) => {}
            }
        }
    }
    first.map(str::to_string)
}

// --- Offline response model & evaluation ------------------------------------------------------

#[derive(Debug)]
struct HttpResult {
    status: i32,
    json: Option<Json>,
}

impl HttpResult {
    fn status(status: i32) -> Self {
        Self { status, json: None }
    }
}

#[derive(Debug)]
enum ResponseSpec {
    /// Explicit failure sentinel (`STATUS_HTTP_CONNECT_FAIL`, etc.) or `None` for skipped/null.
    Error(Option<i32>),
    /// Explicit HTTP response.
    Http {
        status: i32,
        body: Option<String>,
        json: Option<Json>,
        location: Option<String>,
        raw_status: bool,
    },
}

fn parse_responses_file(src: &str) -> Option<HashMap<String, ResponseSpec>> {
    let Json::Object(entries) = parse_json(src).ok()? else {
        return None;
    };
    let mut map = HashMap::with_capacity(entries.len());
    for (url, val) in entries {
        if let Some(spec) = parse_response_spec(val) {
            map.insert(url, spec);
        }
    }
    Some(map)
}

fn parse_response_spec(val: Json) -> Option<ResponseSpec> {
    match val {
        // Shorthand: raw DAL JSON array directly implies HTTP 200 with that JSON payload.
        arr @ Json::Array(_) => Some(ResponseSpec::Http {
            status: 200,
            body: None,
            json: Some(arr),
            location: None,
            raw_status: false,
        }),
        Json::Object(fields) => {
            let mut error: Option<String> = None;
            let mut status: Option<i32> = None;
            let mut body: Option<String> = None;
            let mut json: Option<Json> = None;
            let mut location: Option<String> = None;
            let mut raw_status = false;

            for (k, v) in fields {
                match k.as_str() {
                    "error" => {
                        if let Json::String(s) = v {
                            error = Some(s);
                        }
                    }
                    "status" => {
                        if let Json::Number(n) = v {
                            status = n.parse::<i32>().ok();
                        }
                    }
                    "body" => {
                        if let Json::String(s) = v {
                            body = Some(s);
                        }
                    }
                    "json" => {
                        json = Some(v);
                    }
                    "location" | "Location" => {
                        if let Json::String(s) = v {
                            location = Some(s);
                        }
                    }
                    "raw_status" => {
                        if let Json::Bool(b) = v {
                            raw_status = b;
                        }
                    }
                    _ => {}
                }
            }

            if let Some(err) = error {
                let code = match err.as_str() {
                    "connect_fail" | "http_connect_fail" | "io_error" => Some(STATUS_HTTP_CONNECT_FAIL),
                    "malformed_url" => Some(STATUS_MALFORMED_URL),
                    "unknown_host" => Some(STATUS_UNKNOWN_HOST),
                    "not_found" => Some(STATUS_NOT_FOUND),
                    "wrong_json_syntax" => Some(STATUS_WRONG_JSON_SYNTAX),
                    "json_parse_fail" => Some(STATUS_JSON_PARSE_FAIL),
                    "null" | "none" | "skip" => None,
                    _ => return None,
                };
                return Some(ResponseSpec::Error(code));
            }

            let status = status.or_else(|| (body.is_some() || json.is_some()).then_some(200))?;
            if status < 0 {
                return Some(ResponseSpec::Error(Some(status)));
            }
            Some(ResponseSpec::Http { status, body, json, location, raw_status })
        }
        _ => None,
    }
}

/// Evaluate a response entry, reproducing `AppLinksAutoVerifyDetector.getJson(client, url, redirects)`.
fn eval_response(
    map: &HashMap<String, ResponseSpec>,
    url: &str,
    origin_fallback: Option<&str>,
    redirects: u32,
) -> Option<HttpResult> {
    let spec = map
        .get(url)
        .or_else(|| origin_fallback.and_then(|k| map.get(k)))?;

    match spec {
        ResponseSpec::Error(code) => code.map(HttpResult::status),
        ResponseSpec::Http { status, body, json, location, raw_status } => {
            let status = *status;
            // 301 / 302 redirect handling (exact match to `getJson` tableswitch).
            if status == 301 || status == 302 {
                if redirects < MAX_REDIRECTS {
                    if let Some(loc) = location.as_deref() {
                        if !loc.is_empty() && loc != url {
                            return eval_response(map, loc, None, redirects + 1);
                        }
                    }
                }
                return Some(HttpResult::status(status));
            }

            // Real Java `HttpURLConnection.getInputStream()` throws `FileNotFoundException` on
            // HTTP 404/410 and `IOException` on other 4xx/5xx responses.
            if !*raw_status && status >= 400 {
                return if status == 404 || status == 410 {
                    Some(HttpResult::status(STATUS_NOT_FOUND))
                } else {
                    Some(HttpResult::status(STATUS_HTTP_CONNECT_FAIL))
                };
            }

            if let Some(j) = json {
                return Some(HttpResult { status, json: Some(j.clone()) });
            }
            if let Some(b) = body {
                // Gson `JsonParser.parse("")` returns `JsonNull.INSTANCE`, not `JsonSyntaxException`.
                if b.trim().is_empty() {
                    return Some(HttpResult { status, json: Some(Json::Null) });
                }
                return match parse_json(b) {
                    Ok(parsed) => Some(HttpResult { status, json: Some(parsed) }),
                    Err(()) => Some(HttpResult::status(STATUS_WRONG_JSON_SYNTAX)),
                };
            }
            Some(HttpResult::status(status))
        }
    }
}

/// Exact translation of `AppLinksAutoVerifyDetector.Companion.getPackageNameFromJson`.
fn get_package_names_from_json(json: &Json) -> Vec<String> {
    let mut packages = Vec::new();
    let Json::Array(items) = json else { return packages };
    for item in items {
        let Json::Object(fields) = item else { continue };
        let Some(Json::Object(target)) = json_field(fields, "target") else { continue };
        let ns = json_field(target, "namespace").and_then(json_as_string);
        let pkg = json_field(target, "package_name").and_then(json_as_string);
        if ns == Some("android_app") {
            if let Some(pkg) = pkg {
                packages.push(pkg.to_string());
            }
        }
    }
    packages
}

fn json_field<'a>(fields: &'a [(String, Json)], name: &str) -> Option<&'a Json> {
    fields.iter().rev().find(|(k, _)| k == name).map(|(_, v)| v)
}

fn json_as_string(v: &Json) -> Option<&str> {
    match v {
        Json::String(s) => Some(s.as_str()),
        Json::Number(n) => Some(n.as_str()),
        Json::Bool(true) => Some("true"),
        Json::Bool(false) => Some("false"),
        Json::Null | Json::Array(_) | Json::Object(_) => None,
    }
}

// --- Zero-dependency RFC 8259 JSON parser -----------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

const MAX_JSON_DEPTH: usize = 128;

fn parse_json(src: &str) -> Result<Json, ()> {
    let mut p = JsonParser { bytes: src.as_bytes(), pos: 0 };
    let val = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(());
    }
    Ok(val)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n') {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<Json, ()> {
        if depth > MAX_JSON_DEPTH {
            return Err(());
        }
        self.skip_ws();
        match self.peek().ok_or(())? {
            b'{' => self.parse_object(depth + 1),
            b'[' => self.parse_array(depth + 1),
            b'"' => self.parse_string().map(Json::String),
            b't' => self.eat(b"true").map(|()| Json::Bool(true)),
            b'f' => self.eat(b"false").map(|()| Json::Bool(false)),
            b'n' => self.eat(b"null").map(|()| Json::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(Json::Number),
            _ => Err(()),
        }
    }

    fn eat(&mut self, lit: &[u8]) -> Result<(), ()> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(())
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Json, ()> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut fields = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(());
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(());
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            fields.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Json::Object(fields));
                }
                _ => return Err(()),
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<Json, ()> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Json::Array(items));
                }
                _ => return Err(()),
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, ()> {
        self.pos += 1; // opening '"'
        let mut out = String::new();
        let mut chunk_start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            match b {
                b'"' => {
                    out.push_str(std::str::from_utf8(&self.bytes[chunk_start..self.pos]).map_err(|_| ())?);
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    out.push_str(std::str::from_utf8(&self.bytes[chunk_start..self.pos]).map_err(|_| ())?);
                    self.pos += 1;
                    let esc = self.peek().ok_or(())?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.parse_hex4()?;
                            let ch = if (0xD800..=0xDBFF).contains(&hi) {
                                // UTF-16 surrogate pair.
                                if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                    return Err(());
                                }
                                self.pos += 2;
                                let lo = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&lo) {
                                    return Err(());
                                }
                                let cp = 0x10000 + (((hi as u32 - 0xD800) << 10) | (lo as u32 - 0xDC00));
                                char::from_u32(cp).ok_or(())?
                            } else if (0xDC00..=0xDFFF).contains(&hi) {
                                return Err(());
                            } else {
                                char::from_u32(hi as u32).ok_or(())?
                            };
                            out.push(ch);
                        }
                        _ => return Err(()),
                    }
                    chunk_start = self.pos;
                }
                0x00..=0x1F => return Err(()),
                _ => self.pos += 1,
            }
        }
        Err(())
    }

    fn parse_hex4(&mut self) -> Result<u16, ()> {
        let slice = self.bytes.get(self.pos..self.pos + 4).ok_or(())?;
        let s = std::str::from_utf8(slice).map_err(|_| ())?;
        let val = u16::from_str_radix(s, 16).map_err(|_| ())?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<String, ()> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
            _ => return Err(()),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !self.peek().is_some_and(|b| b.is_ascii_digit()) {
                return Err(());
            }
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !self.peek().is_some_and(|b| b.is_ascii_digit()) {
                return Err(());
            }
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .map(str::to_string)
            .map_err(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_parser_handles_valid_and_invalid_inputs() {
        assert_eq!(parse_json("null"), Ok(Json::Null));
        assert_eq!(parse_json("true"), Ok(Json::Bool(true)));
        assert_eq!(parse_json("-42.5e+2"), Ok(Json::Number("-42.5e+2".into())));
        assert_eq!(parse_json(r#""a\nb\u0041\uD83D\uDE00""#), Ok(Json::String("a\nbA😀".into())));
        assert!(parse_json("[] trailing").is_err());
        assert!(parse_json("{{{invalid").is_err());
        assert!(parse_json("[1,]").is_err());
        assert!(parse_json("").is_err());
    }

    #[test]
    fn extract_android_app_packages_from_dal_json() {
        let j = parse_json(
            r#"[
                {"target": {"namespace": "web", "site": "https://example.com"}},
                {"target": {"namespace": "android_app", "package_name": "com.example.one"}},
                {"target": {"namespace": "android_app", "package_name": "com.example.two"}},
                "ignored"
            ]"#,
        )
        .unwrap();
        assert_eq!(get_package_names_from_json(&j), vec!["com.example.one", "com.example.two"]);
    }

    #[test]
    fn redirects_stop_after_three_hops_or_self_loop() {
        let map = parse_responses_file(
            r#"{
                "http://h0/.well-known/assetlinks.json": {"status": 301, "location": "http://h1/.well-known/assetlinks.json"},
                "http://h1/.well-known/assetlinks.json": {"status": 302, "location": "http://h2/.well-known/assetlinks.json"},
                "http://h2/.well-known/assetlinks.json": {"status": 301, "location": "http://h3/.well-known/assetlinks.json"},
                "http://h3/.well-known/assetlinks.json": {"status": 302, "location": "http://h4/.well-known/assetlinks.json"},
                "http://h4/.well-known/assetlinks.json": {"status": 404},
                "http://self/.well-known/assetlinks.json": {"status": 301, "location": "http://self/.well-known/assetlinks.json"}
            }"#,
        )
        .unwrap();
        // 3 hops from h0 reaches h3 which is 302, and redirects == 3 stops without fetching h4.
        assert_eq!(eval_response(&map, "http://h0/.well-known/assetlinks.json", None, 0).unwrap().status, 302);
        // 3 hops from h1 reaches h4 (404 -> STATUS_NOT_FOUND).
        assert_eq!(
            eval_response(&map, "http://h1/.well-known/assetlinks.json", None, 0).unwrap().status,
            STATUS_NOT_FOUND
        );
        // Self-redirect stops immediately at 301.
        assert_eq!(eval_response(&map, "http://self/.well-known/assetlinks.json", None, 0).unwrap().status, 301);
    }
}
