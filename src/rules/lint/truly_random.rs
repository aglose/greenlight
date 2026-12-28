//! lint's `SecureRandomGeneratorDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/SecureRandomGeneratorDetector.java`.
//! Issues:
//! - TrulyRandom: Weak RNG (bytecode, `Scope.CLASS_FILE_SCOPE`, default active, warning)
//!
//! Scans compiled `.class` files (`FileKind::Blob` under `bin/classes`, `build/classes`, and
//! `build/tmp/kotlin-classes`) for JVM bytecode calls to `KeyGenerator`, `KeyPairGenerator`,
//! `KeyAgreement`, `SecureRandom`, `SSLEngine`, `javax/crypto/Signature`, and `Cipher` when
//! `minSdk <= 18`. Suppresses the project when `Class.forName` loads Harmony's `NativeCrypto`
//! workaround or when the first matching call is suppressed via `@SuppressLint` in bytecode.
//! Maps the first call's `LineNumberTable` entry back to its source file (`Location.create`) when
//! found, falling back to a file-level finding on the `.class` file (or source file without line
//! numbers).

use super::foreground_service_permission::{depends_on, CLI};
use crate::classpath::classfile::mutf8;
use crate::rules::prelude::*;
use std::collections::{HashMap, HashSet};

pub const IMPLEMENTED: bool = true;

pub static TRULY_RANDOM: RuleMeta = RuleMeta {
    id: "TrulyRandom",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&TRULY_RANDOM];

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const MESSAGE: &str = "Potentially insecure random numbers on Android 4.3 and older. Read https://android-developers.blogspot.com/2013/08/some-securerandom-thoughts.html for more info.";

const JAVA_LANG_CLASS: &str = "java/lang/Class";
const NATIVE_CRYPTO: &str = "org.apache.harmony.xnet.provider.jsse.NativeCrypto";
const OWNER_SECURE_RANDOM: &str = "java/security/SecureRandom";
const JAVAX_CRYPTO_KEY_GENERATOR: &str = "javax/crypto/KeyGenerator";
const JAVAX_CRYPTO_KEY_AGREEMENT: &str = "javax/crypto/KeyAgreement";
const JAVA_SECURITY_KEY_PAIR_GENERATOR: &str = "java/security/KeyPairGenerator";
const JAVAX_CRYPTO_SIGNATURE: &str = "javax/crypto/Signature";
const JAVAX_CRYPTO_CIPHER: &str = "javax/crypto/Cipher";
const JAVAX_NET_SSL_SSLENGINE: &str = "javax/net/ssl/SSLEngine";

const OP_ICONST_1: u8 = 0x04;
const OP_ICONST_3: u8 = 0x06;
const OP_LDC: u8 = 0x12;
const OP_LDC_W: u8 = 0x13;
const OP_GETSTATIC: u8 = 0xB2;
const OP_PUTFIELD: u8 = 0xB5;
const OP_INVOKEVIRTUAL: u8 = 0xB6;
const OP_INVOKESPECIAL: u8 = 0xB7;
const OP_INVOKESTATIC: u8 = 0xB8;
const OP_INVOKEINTERFACE: u8 = 0xB9;

const FACT_MANIFEST_MIN_SDK: u16 = 1;

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Manifest]
    }

    fn elements(&self) -> &'static [&'static str] {
        &["uses-sdk"]
    }

    fn element(&self, f: &XmlFile, e: u32, out: &mut Sink) {
        if let Some(a) = f.android(e, b"minSdkVersion") {
            let v = f.value(a);
            if let Ok(s) = std::str::from_utf8(&v) {
                if let Ok(n) = s.trim().parse::<u32>() {
                    out.fact(FACT_MANIFEST_MIN_SDK, e, a.value_start, b"", b"", b"", n as u64);
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        if !out.is_enabled(&TRULY_RANDOM) {
            return;
        }

        // Collect all candidate `.class` blob files.
        let mut class_files: Vec<u32> = Vec::new();
        for (i, sf) in p.files.iter().enumerate() {
            if sf.kind == FileKind::Blob && sf.rel.ends_with(".class") {
                class_files.push(i as u32);
            }
        }
        if class_files.is_empty() {
            return;
        }

        // Per-module manifest minSdkVersion facts (non-test manifests only in Gradle layouts).
        let mut manifest_min_sdk: HashMap<u32, u32> = HashMap::new();
        for fact in p.own_lint_order(FACT_MANIFEST_MIN_SDK) {
            if !p.modules.is_empty() && p.in_test_sources(fact.file) {
                continue;
            }
            manifest_min_sdk.entry(p.module(fact.file)).or_insert(fact.n as u32);
        }

        // Build root projects to analyze (matches LintDriver's afterCheckRootProject scoping).
        let roots = root_projects(p, &class_files);
        let active_roots: Vec<u32> = roots.into_iter().filter(|&r| root_min_sdk(p, r, &manifest_min_sdk) <= 18).collect();
        if active_roots.is_empty() {
            return;
        }

        // Group `.class` files by module, sorted in Java `File.compareTo` (path) order, matching
        // `ClassEntry.fromLazyClassPath`'s `classFiles.sort()`.
        class_files.sort_unstable_by(|&a, &b| p.path(a).cmp(p.path(b)));
        let parsed = p.read_files(&class_files, |_, bytes| bytes.and_then(parse_class));

        let mut by_module: HashMap<u32, Vec<(u32, ParsedClass)>> = HashMap::new();
        for (file_idx, cls) in class_files.into_iter().zip(parsed) {
            let Some(cls) = cls else { continue };
            let m = p.module(file_idx);
            if is_test_class_file(p, file_idx, m, &cls.this_class) {
                continue;
            }
            by_module.entry(m).or_default().push((file_idx, cls));
        }

        let mut reported: HashSet<(u32, u32, u32)> = HashSet::new();

        for root in active_roots {
            let modules_to_check = modules_for_root(p, root);
            let mut hit: Option<CallHit> = None;
            let mut ignore = false;

            for m in modules_to_check {
                if ignore {
                    break;
                }
                let Some(entries) = by_module.get(&m) else { continue };
                let mod_min_sdk = module_min_sdk(p, m, &manifest_min_sdk);
                let mut outer_stack: Vec<&ParsedClass> = Vec::new();

                for (file_idx, cls) in entries {
                    while let Some(top) = outer_stack.last() {
                        if cls.this_class.len() > top.this_class.len()
                            && cls.this_class.as_bytes()[top.this_class.len()] == b'$'
                            && cls.this_class.starts_with(&top.this_class)
                        {
                            break;
                        }
                        outer_stack.pop();
                    }
                    outer_stack.push(cls);

                    scan_class(cls, *file_idx, mod_min_sdk, &outer_stack, &mut hit, &mut ignore);
                    if ignore {
                        break;
                    }
                }
            }

            if ignore {
                continue;
            }
            let Some(hit) = hit else { continue };
            let (rep_file, line, col) = resolve_hit_location(p, &hit);
            if !reported.insert((rep_file, line, col)) {
                continue;
            }
            if line == 0 && col == 0 {
                out.report_file(&TRULY_RANDOM, rep_file, MESSAGE);
            } else {
                out.report_at(&TRULY_RANDOM, rep_file, line, col, MESSAGE);
            }
        }
    }
}

/// Root projects to analyze: `CLI` in command-line layout; otherwise every application module plus
/// every module not depended upon by any application module, plus `CLI` if any `.class` sits
/// outside every Gradle module.
fn root_projects(p: &Project, class_files: &[u32]) -> Vec<u32> {
    if p.modules.is_empty() {
        return vec![CLI];
    }
    let mut roots: Vec<u32> = Vec::new();
    for (i, mi) in p.module_info.iter().enumerate() {
        let m = i as u32;
        if mi.kind == ModuleKind::Application {
            roots.push(m);
        } else {
            let used_by_app = p
                .module_info
                .iter()
                .enumerate()
                .any(|(j, app)| app.kind == ModuleKind::Application && j != i && depends_on(p, j as u32, m));
            if !used_by_app {
                roots.push(m);
            }
        }
    }
    if class_files.iter().any(|&f| p.module(f) == u32::MAX) {
        roots.push(CLI);
    }
    roots
}

/// Modules belonging to `root`, in lint's check order (library dependencies before main module).
fn modules_for_root(p: &Project, root: u32) -> Vec<u32> {
    if root == CLI {
        return vec![u32::MAX];
    }
    let mut deps = p.transitive_deps(root);
    if deps.len() > 1 {
        let main = deps.remove(0);
        deps.push(main);
    }
    deps
}

fn root_min_sdk(p: &Project, root: u32, manifest_min_sdk: &HashMap<u32, u32>) -> u32 {
    if root == CLI {
        return p.min_sdk;
    }
    module_min_sdk(p, root, manifest_min_sdk)
}

fn module_min_sdk(p: &Project, m: u32, manifest_min_sdk: &HashMap<u32, u32>) -> u32 {
    if m == u32::MAX {
        return p.min_sdk;
    }
    p.module_info
        .get(m as usize)
        .and_then(|mi| mi.min_sdk)
        .or_else(|| manifest_min_sdk.get(&m).copied())
        .or_else(|| p.min_sdk_known.then_some(p.min_sdk))
        .unwrap_or(1)
}

/// Whether a `.class` file under `build/classes/` or `build/tmp/kotlin-classes/` belongs to a
/// Gradle test compilation variant (e.g. `test`, `androidTest`, `debugUnitTest`,
/// `debugAndroidTest`, `testFixtures`). Uses `this_class` to strip the package/class suffix so a
/// package named `test.pkg` under `bin/classes` or `build/classes` is never mistaken for a test
/// variant.
fn is_test_class_file(p: &Project, file_idx: u32, module: u32, this_class: &str) -> bool {
    let rel = p.path(file_idx);
    let mod_dir = if module == u32::MAX { "" } else { p.modules.get(module as usize).map_or("", String::as_str) };
    let inner = if mod_dir.is_empty() {
        rel
    } else {
        rel.strip_prefix(mod_dir).and_then(|s| s.strip_prefix('/')).unwrap_or(rel)
    };
    is_test_class_path(inner, this_class)
}

fn is_test_class_path(inner: &str, this_class: &str) -> bool {
    let bin_dir = strip_class_suffix(inner, this_class);
    let variant_rest = if let Some(rest) = bin_dir.strip_prefix("build/classes") {
        rest.trim_start_matches('/')
    } else if let Some(rest) = bin_dir.strip_prefix("build/tmp/kotlin-classes") {
        rest.trim_start_matches('/')
    } else {
        return false;
    };
    variant_rest.split('/').filter(|s| !s.is_empty()).any(is_test_variant_seg)
}

fn strip_class_suffix<'a>(inner: &'a str, this_class: &str) -> &'a str {
    let Some(without_ext) = inner.strip_suffix(".class") else { return inner };
    if let Some(prefix) = without_ext.strip_suffix(this_class) {
        if prefix.is_empty() {
            return "";
        }
        if let Some(dir) = prefix.strip_suffix('/') {
            return dir;
        }
    }
    inner.rsplit_once('/').map_or("", |(d, _)| d)
}

fn is_test_variant_seg(seg: &str) -> bool {
    if matches!(seg, "test" | "androidTest" | "testFixtures") {
        return true;
    }
    if seg.starts_with("androidTest") || seg.ends_with("Test") || seg.ends_with("Tests") {
        return true;
    }
    if let Some(rest) = seg.strip_prefix("test") {
        return rest.as_bytes().first().is_some_and(|b| b.is_ascii_uppercase());
    }
    false
}

// -----------------------------------------------------------------------------------------------
// Detector logic (`SecureRandomGeneratorDetector.checkCall` + `LintDriver.isSuppressed`)
// -----------------------------------------------------------------------------------------------

struct CallHit {
    class_file: u32,
    this_class: String,
    source_file: Option<String>,
    owner: String,
    name: String,
    line: Option<u32>,
}

fn scan_class(
    cls: &ParsedClass,
    file_idx: u32,
    mod_min_sdk: u32,
    outer_stack: &[&ParsedClass],
    hit: &mut Option<CallHit>,
    ignore: &mut bool,
) {
    for method in &cls.methods {
        for (idx, insn) in method.insns.iter().enumerate() {
            if *ignore {
                return;
            }
            let Insn::Method { pc, opcode, owner, name, desc } = insn else { continue };

            // `AsmVisitor` dispatches applicable owners first, then applicable names (`forName`).
            // Since `SecureRandomGeneratorDetector.checkCall` branches on `name == "forName"`
            // before checking the owner, both orders produce the exact same behavior.
            if name == "forName" {
                if *opcode == OP_INVOKESTATIC && owner == JAVA_LANG_CLASS {
                    if idx > 0 && matches!(method.insns[idx - 1], Insn::LdcNativeCrypto) {
                        *ignore = true;
                        return;
                    }
                }
                continue;
            }

            if !is_applicable_owner(owner) {
                continue;
            }

            let warn = if owner == JAVAX_CRYPTO_SIGNATURE {
                name == "initSign"
            } else if owner == JAVAX_CRYPTO_CIPHER {
                if name == "init" {
                    let arity = desc_arity(desc);
                    arity > 0
                        && idx >= arity
                        && matches!(method.insns[idx - arity], Insn::Other(OP_ICONST_1 | OP_ICONST_3))
                } else {
                    false
                }
            } else {
                matches!(name.as_str(), "getInstance" | "<init>" | "wrap" | "unwrap")
            };

            if !warn {
                continue;
            }
            if hit.is_some() {
                continue;
            }
            if mod_min_sdk > 18 {
                *ignore = true;
                return;
            }
            if is_suppressed_method(cls, method, idx, outer_stack) {
                *ignore = true;
                return;
            }
            *hit = Some(CallHit {
                class_file: file_idx,
                this_class: cls.this_class.clone(),
                source_file: cls.source_file.clone(),
                owner: owner.clone(),
                name: name.clone(),
                line: find_line_number(&method.line_numbers, *pc),
            });
        }
    }
}

fn is_applicable_owner(owner: &str) -> bool {
    matches!(
        owner,
        JAVAX_CRYPTO_KEY_GENERATOR
            | JAVA_SECURITY_KEY_PAIR_GENERATOR
            | JAVAX_CRYPTO_KEY_AGREEMENT
            | OWNER_SECURE_RANDOM
            | JAVAX_NET_SSL_SSLENGINE
            | JAVAX_CRYPTO_SIGNATURE
            | JAVAX_CRYPTO_CIPHER
    )
}

/// Exact port of `SecureRandomGeneratorDetector.getDescArity`.
fn desc_arity(desc: &str) -> usize {
    let bytes = desc.as_bytes();
    let mut arity = 0usize;
    let mut i = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b')' => break,
            b'L' => {
                arity += 1;
                match bytes[i..].iter().position(|&b| b == b';') {
                    Some(semi) => i += semi + 1,
                    None => break,
                }
            }
            _ => {
                arity += 1;
                i += 1;
            }
        }
    }
    arity
}

/// Exact port of `LintDriver.isSuppressed(ISSUE, classNode, method, call)`.
fn is_suppressed_method(cls: &ParsedClass, method: &ParsedMethod, call_idx: usize, outer_stack: &[&ParsedClass]) -> bool {
    if method.has_invisible_annotations {
        return method.suppress_truly_random;
    }
    if method.name.starts_with('<') {
        if let Some(Insn::Field { owner, name }) = method.insns.get(call_idx + 1) {
            if is_field_suppressed(cls, owner, name, outer_stack) {
                return true;
            }
        } else if cls.outer_class.is_some() && !cls.has_outer_method && is_anonymous_class(&cls.this_class) {
            if is_suppressed_class(cls, outer_stack) {
                return true;
            }
        }
    }
    false
}

/// Exact port of `LintDriver.findField` + `LintDriver.isSuppressed(ISSUE, field)`.
fn is_field_suppressed(cls: &ParsedClass, owner: &str, name: &str, outer_stack: &[&ParsedClass]) -> bool {
    let mut current: Option<&ParsedClass> = Some(cls);
    let mut pos = outer_stack.len();
    while let Some(c) = current {
        if c.this_class == owner {
            return c.suppressed_fields.iter().any(|f| f == name);
        }
        current = get_outer_class(c, outer_stack, &mut pos);
    }
    false
}

/// Exact port of `LintDriver.isSuppressed(ISSUE, classNode)`.
fn is_suppressed_class(cls: &ParsedClass, outer_stack: &[&ParsedClass]) -> bool {
    if cls.has_invisible_annotations {
        return cls.suppress_truly_random;
    }
    if cls.outer_class.is_some() && !cls.has_outer_method && is_anonymous_class(&cls.this_class) {
        let mut pos = outer_stack.len();
        if let Some(outer) = get_outer_class(cls, outer_stack, &mut pos) {
            let sub_stack = &outer_stack[..pos];
            for ctor_name in ["<init>", "<clinit>"] {
                if let Some(m) = outer.methods.iter().find(|m| m.name == ctor_name) {
                    if let Some(call_idx) = m.insns.iter().position(|insn| {
                        matches!(insn, Insn::Method { opcode, owner, .. } if *opcode == OP_INVOKESPECIAL && owner == &cls.this_class)
                    }) {
                        if is_suppressed_method(outer, m, call_idx, sub_stack) {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// Exact port of `LintDriver.getOuterClassNode`.
fn get_outer_class<'a>(cls: &ParsedClass, outer_stack: &[&'a ParsedClass], pos: &mut usize) -> Option<&'a ParsedClass> {
    if let Some(outer_name) = cls.outer_class.as_deref() {
        for i in (0..*pos).rev() {
            if outer_stack[i].this_class == outer_name {
                *pos = i + 1;
                return Some(outer_stack[i]);
            }
        }
        return None;
    }
    for i in (0..*pos).rev() {
        if std::ptr::eq(outer_stack[i], cls) {
            if i > 0 {
                *pos = i;
                return Some(outer_stack[i - 1]);
            }
            return None;
        }
    }
    None
}

fn is_anonymous_class(internal_name: &str) -> bool {
    if let Some(idx) = internal_name.rfind('$') {
        if let Some(&b) = internal_name.as_bytes().get(idx + 1) {
            return b.is_ascii_digit();
        }
    }
    false
}

/// Exact port of `ClassContext.findLineNumber(instruction)` on a method's `LineNumberTable`.
fn find_line_number(table: &[(u16, u16)], pc: u32) -> Option<u32> {
    if table.is_empty() {
        return None;
    }
    // Search backwards: largest `start_pc <= pc` (last entry in table if tied).
    let mut best_back: Option<(u32, u32)> = None;
    for &(start_pc, line) in table {
        let spc = start_pc as u32;
        if spc <= pc {
            if best_back.is_none_or(|(best_pc, _)| spc >= best_pc) {
                best_back = Some((spc, line as u32));
            }
        }
    }
    if let Some((_, line)) = best_back {
        return Some(line);
    }
    // Search forwards: smallest `start_pc > pc` (first entry in table if tied).
    let mut best_fwd: Option<(u32, u32)> = None;
    for &(start_pc, line) in table {
        let spc = start_pc as u32;
        if spc > pc && best_fwd.is_none_or(|(best_pc, _)| spc < best_pc) {
            best_fwd = Some((spc, line as u32));
        }
    }
    best_fwd.map(|(_, line)| line)
}

// -----------------------------------------------------------------------------------------------
// Source location resolution (`ClassContext.getSourceFile` + `ClassContext.getLocation` +
// `Location.create`)
// -----------------------------------------------------------------------------------------------

fn resolve_hit_location(p: &Project, hit: &CallHit) -> (u32, u32, u32) {
    let Some(source_idx) = find_source_file(p, hit) else {
        return (hit.class_file, 0, 0);
    };
    let Some(line) = hit.line else {
        return (source_idx, 0, 0);
    };
    let bytes = p.read_files(&[source_idx], |_, b| b.map(|b| String::from_utf8_lossy(b).into_owned()));
    let Some(contents) = bytes.into_iter().next().flatten() else {
        return (source_idx, 0, 0);
    };

    let is_ctor = hit.name == "<init>";
    let raw_pattern = if is_ctor { hit.owner.as_str() } else { hit.name.as_str() };
    let pattern = raw_pattern.rsplit('$').next().unwrap_or(raw_pattern);
    let pattern = pattern.rsplit('/').next().unwrap_or(pattern);

    let (rep_line, rep_col) = location_for_line(&contents, line, pattern, is_ctor);
    (source_idx, rep_line, rep_col)
}

/// Match `ClassContext.getSourceFile()` against `p.files`.
fn find_source_file(p: &Project, hit: &CallHit) -> Option<u32> {
    let source_name = match hit.source_file.as_deref() {
        Some(s) if !s.is_empty() => std::borrow::Cow::Borrowed(s),
        _ => {
            let class_path = p.path(hit.class_file);
            let file_name = class_path.rsplit('/').next().unwrap_or(class_path);
            let stem = file_name.strip_suffix(".class").unwrap_or(file_name);
            let outer = stem.split('$').next().unwrap_or(stem);
            std::borrow::Cow::Owned(format!("{outer}.java"))
        }
    };
    let pkg_dir = hit.this_class.rsplit_once('/').map_or("", |(d, _)| d);
    let target_rel = if pkg_dir.is_empty() {
        source_name.into_owned()
    } else {
        format!("{pkg_dir}/{source_name}")
    };

    let class_mod = p.module(hit.class_file);
    let mod_dir = if class_mod == u32::MAX {
        ""
    } else {
        p.modules.get(class_mod as usize).map_or("", String::as_str)
    };
    let is_gradle = !p.modules.is_empty();

    let mut best: Option<(u32, u32)> = None; // (rank, file_idx)
    for (i, sf) in p.files.iter().enumerate() {
        if !matches!(sf.kind, FileKind::Kotlin | FileKind::Java) {
            continue;
        }
        let idx = i as u32;
        if p.module(idx) != class_mod {
            continue;
        }
        if is_gradle && p.in_test_sources(idx) {
            continue;
        }
        let inner = if mod_dir.is_empty() {
            sf.rel.as_str()
        } else {
            let Some(rest) = sf.rel.strip_prefix(mod_dir).and_then(|s| s.strip_prefix('/')) else { continue };
            rest
        };
        let Some(prefix) = inner.strip_suffix(&target_rel) else { continue };
        let src_root = match prefix.strip_suffix('/') {
            Some(r) => r,
            None if prefix.is_empty() => "",
            None => continue,
        };
        if !is_source_root(p, idx, src_root, is_gradle) {
            continue;
        }
        let rank = p.lint_rank(idx);
        if best.is_none_or(|(best_rank, _)| rank < best_rank) {
            best = Some((rank, idx));
        }
    }
    best.map(|(_, idx)| idx)
}

fn is_source_root(p: &Project, file_idx: u32, src_root: &str, is_gradle: bool) -> bool {
    if let Some((_, sd)) = p.model.as_deref().and_then(|m| m.source_dir_for_file(p.path(file_idx))) {
        return matches!(sd.kind.as_str(), "java" | "kotlin")
            && !(sd.set.starts_with("test") || sd.set.starts_with("androidTest") || sd.set.ends_with("Test"));
    }
    if !is_gradle {
        // Command-line lint default source roots: `src`, `gen`, or standard `src/<set>/java|kotlin`.
        if matches!(src_root, "src" | "gen") {
            return true;
        }
    }
    // Standard Gradle layout: `src/<set>/java` or `src/<set>/kotlin` (or bare `src`).
    if src_root == "src" {
        return true;
    }
    if let Some(rest) = src_root.strip_prefix("src/") {
        let mut parts = rest.split('/');
        let Some(_set) = parts.next() else { return false };
        let Some(lang) = parts.next() else { return false };
        return parts.next().is_none() && matches!(lang, "java" | "kotlin");
    }
    false
}

/// Exact port of `Location.create(file, contents, line - 1, pattern, null, hints)` with
/// `SearchHints.create(FORWARD).matchJavaSymbol()` (plus `.matchConstructor()` when `is_ctor`).
/// Returns `(1-based line, 1-based UTF-16 col)`, or `(line, 0)` when pattern not found, or
/// `(0, 0)` when `line` is out of range.
fn location_for_line(contents: &str, line1: u32, pattern: &str, is_ctor: bool) -> (u32, u32) {
    let mut line_starts: Vec<usize> = vec![0];
    for (i, b) in contents.bytes().enumerate() {
        if b == b'\n' {
            line_starts.push(i + 1);
        }
    }
    let line0 = (line1 as usize).saturating_sub(1);
    let offset = if line0 == 0 {
        0
    } else if line0 < line_starts.len() {
        line_starts[line0]
    } else {
        return (0, 0);
    };

    if let Some(hit) = find_next_match(contents, offset, pattern, is_ctor) {
        let hit_line0 = line_starts.partition_point(|&s| s <= hit).saturating_sub(1);
        let col0 = java::utf16_len(&contents[line_starts[hit_line0]..hit]);
        return (hit_line0 as u32 + 1, col0 as u32 + 1);
    }
    (line0 as u32 + 1, 0)
}

fn find_next_match(contents: &str, start: usize, pattern: &str, is_ctor: bool) -> Option<usize> {
    let mut ctor_idx: Option<usize> = None;
    if is_ctor {
        if let Some(rel) = contents[start..].find("super") {
            let idx = start + rel;
            if is_symbol_match(contents, idx, "super", true) {
                ctor_idx = Some(idx);
            }
        }
    }
    if pattern.is_empty() {
        return ctor_idx;
    }
    let step = pattern.len().max(1);
    let mut cur = start;
    while cur < contents.len() {
        let Some(rel) = contents[cur..].find(pattern) else {
            return ctor_idx;
        };
        let idx = cur + rel;
        if is_symbol_match(contents, idx, pattern, false) {
            return Some(match ctor_idx {
                Some(ci) => ci.min(idx),
                None => idx,
            });
        }
        cur = idx + step;
        while cur < contents.len() && !contents.is_char_boundary(cur) {
            cur += 1;
        }
    }
    ctor_idx
}

fn is_symbol_match(contents: &str, idx: usize, pattern: &str, check_super_paren: bool) -> bool {
    let prev = contents[..idx].chars().next_back().unwrap_or('\n');
    let after = idx + pattern.len();
    let next = contents[after..].chars().next().unwrap_or('\n');

    // `matchJavaSymbol()` implies both `isWholeWord` and `isJavaSymbol`.
    if java::is_letter(prev) || java::is_letter(next) {
        return false;
    }
    if java::is_java_identifier_part(prev) || java::is_java_identifier_part(next) {
        return false;
    }
    if prev == '"' {
        return false;
    }
    if check_super_paren {
        // `Location.isMatch`: iterate characters after `super` up to `contents.length - 1`.
        let mut iter = contents[after..].chars().peekable();
        while let Some(c) = iter.next() {
            if iter.peek().is_none() {
                break;
            }
            if c == '(' {
                break;
            }
            if !java::is_whitespace(c) {
                return false;
            }
        }
    }
    true
}

// -----------------------------------------------------------------------------------------------
// JVM `.class` bytecode parser (zero-dependency, resilient against truncated/malformed input)
// -----------------------------------------------------------------------------------------------

struct ParsedClass {
    this_class: String,
    source_file: Option<String>,
    outer_class: Option<String>,
    has_outer_method: bool,
    has_invisible_annotations: bool,
    suppress_truly_random: bool,
    suppressed_fields: Vec<String>,
    methods: Vec<ParsedMethod>,
}

struct ParsedMethod {
    name: String,
    has_invisible_annotations: bool,
    suppress_truly_random: bool,
    insns: Vec<Insn>,
    line_numbers: Vec<(u16, u16)>,
}

enum Insn {
    Other(u8),
    LdcNativeCrypto,
    Field { owner: String, name: String },
    Method { pc: u32, opcode: u8, owner: String, name: String, desc: String },
}

#[derive(Clone)]
struct Cur<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Cur<'a> {
    #[inline]
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.p.checked_add(n)?;
        let s = self.d.get(self.p..end)?;
        self.p = end;
        Some(s)
    }

    #[inline]
    fn u1(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    #[inline]
    fn u2(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }

    #[inline]
    fn u4(&mut self) -> Option<u32> {
        let b = self.take(4)?;
        Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}

struct Pool<'a> {
    data: &'a [u8],
    offsets: Vec<u32>,
}

impl<'a> Pool<'a> {
    fn entry(&self, idx: u16, tag: u8) -> Option<Cur<'a>> {
        let at = *self.offsets.get(idx as usize)? as usize;
        if at == 0 || *self.data.get(at)? != tag {
            return None;
        }
        Some(Cur { d: self.data, p: at + 1 })
    }

    fn utf8_bytes(&self, idx: u16) -> Option<&'a [u8]> {
        let mut c = self.entry(idx, 1)?;
        let len = c.u2()? as usize;
        c.take(len)
    }

    fn utf8(&self, idx: u16) -> Option<String> {
        Some(mutf8(self.utf8_bytes(idx)?).into_owned())
    }

    fn class_name(&self, idx: u16) -> Option<String> {
        let name_idx = self.entry(idx, 7)?.u2()?;
        self.utf8(name_idx)
    }

    fn string_const(&self, idx: u16) -> Option<&'a [u8]> {
        let utf8_idx = self.entry(idx, 8)?.u2()?;
        self.utf8_bytes(utf8_idx)
    }

    fn member_ref(&self, idx: u16, expected_tags: &[u8]) -> Option<(String, String, String)> {
        let at = *self.offsets.get(idx as usize)? as usize;
        let tag = *self.data.get(at)?;
        if at == 0 || !expected_tags.contains(&tag) {
            return None;
        }
        let mut c = Cur { d: self.data, p: at + 1 };
        let class_idx = c.u2()?;
        let nat_idx = c.u2()?;
        let owner = self.class_name(class_idx)?;
        let mut nat = self.entry(nat_idx, 12)?;
        let name = self.utf8(nat.u2()?)?;
        let desc = self.utf8(nat.u2()?)?;
        Some((owner, name, desc))
    }
}

fn parse_class(data: &[u8]) -> Option<ParsedClass> {
    let mut c = Cur { d: data, p: 0 };
    if c.u4()? != 0xCAFE_BABE {
        return None;
    }
    let _minor = c.u2()?;
    let _major = c.u2()?;
    let cp_count = c.u2()? as usize;
    if cp_count == 0 {
        return None;
    }
    let mut offsets = vec![0u32; cp_count];
    let mut has_interesting = false;
    let mut i = 1usize;
    while i < cp_count {
        offsets[i] = c.p as u32;
        let tag = c.u1()?;
        match tag {
            1 => {
                let len = c.u2()? as usize;
                let s = c.take(len)?;
                if !has_interesting && is_interesting_utf8(s) {
                    has_interesting = true;
                }
            }
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => {
                c.take(4)?;
            }
            5 | 6 => {
                c.take(8)?;
                i += 1;
            }
            7 | 8 | 16 | 19 | 20 => {
                c.take(2)?;
            }
            15 => {
                c.take(3)?;
            }
            _ => return None,
        }
        i += 1;
    }
    let pool = Pool { data, offsets };

    let _access = c.u2()?;
    let this_class = pool.class_name(c.u2()?)?;
    let _super_class = c.u2()?;
    let ifaces = c.u2()? as usize;
    c.take(ifaces.checked_mul(2)?)?;

    // Fields
    let field_count = c.u2()? as usize;
    let mut suppressed_fields: Vec<String> = Vec::new();
    for _ in 0..field_count {
        let _f_access = c.u2()?;
        let name_idx = c.u2()?;
        let _desc_idx = c.u2()?;
        let attr_count = c.u2()? as usize;
        let mut suppressed = false;
        for _ in 0..attr_count {
            let attr_name = c.u2()?;
            let attr_len = c.u4()? as usize;
            let attr_bytes = c.take(attr_len)?;
            if pool.utf8_bytes(attr_name) == Some(b"RuntimeInvisibleAnnotations")
                && parse_invisible_annotations(&pool, attr_bytes)
            {
                suppressed = true;
            }
        }
        if suppressed {
            if let Some(name) = pool.utf8(name_idx) {
                suppressed_fields.push(name);
            }
        }
    }

    // Methods
    let method_count = c.u2()? as usize;
    let decode_ctors_for_outer = !has_interesting && !suppressed_fields.is_empty();
    let mut methods: Vec<ParsedMethod> = Vec::new();
    for _ in 0..method_count {
        let _m_access = c.u2()?;
        let name_idx = c.u2()?;
        let _desc_idx = c.u2()?;
        let attr_count = c.u2()? as usize;
        let name = pool.utf8(name_idx)?;
        let need_code = has_interesting || (decode_ctors_for_outer && matches!(name.as_str(), "<init>" | "<clinit>"));
        let mut has_invis = false;
        let mut suppress = false;
        let mut insns = Vec::new();
        let mut line_numbers = Vec::new();
        for _ in 0..attr_count {
            let attr_name = c.u2()?;
            let attr_len = c.u4()? as usize;
            let attr_bytes = c.take(attr_len)?;
            match pool.utf8_bytes(attr_name) {
                Some(b"RuntimeInvisibleAnnotations") => {
                    has_invis = true;
                    if parse_invisible_annotations(&pool, attr_bytes) {
                        suppress = true;
                    }
                }
                Some(b"Code") if need_code => {
                    if let Some((decoded, lines)) = parse_code(&pool, attr_bytes) {
                        insns = decoded;
                        line_numbers = lines;
                    }
                }
                _ => {}
            }
        }
        if need_code {
            methods.push(ParsedMethod {
                name,
                has_invisible_annotations: has_invis,
                suppress_truly_random: suppress,
                insns,
                line_numbers,
            });
        }
    }

    // Class attributes
    let class_attr_count = c.u2()? as usize;
    let mut source_file: Option<String> = None;
    let mut outer_class: Option<String> = None;
    let mut has_outer_method = false;
    let mut has_invisible_annotations = false;
    let mut suppress_truly_random = false;
    for _ in 0..class_attr_count {
        let attr_name = c.u2()?;
        let attr_len = c.u4()? as usize;
        let attr_bytes = c.take(attr_len)?;
        match pool.utf8_bytes(attr_name) {
            Some(b"SourceFile") => {
                let mut ac = Cur { d: attr_bytes, p: 0 };
                if let Some(sf_idx) = ac.u2() {
                    source_file = pool.utf8(sf_idx);
                }
            }
            Some(b"EnclosingMethod") => {
                let mut ac = Cur { d: attr_bytes, p: 0 };
                if let (Some(cls_idx), Some(meth_idx)) = (ac.u2(), ac.u2()) {
                    outer_class = pool.class_name(cls_idx);
                    has_outer_method = meth_idx != 0;
                }
            }
            Some(b"RuntimeInvisibleAnnotations") => {
                has_invisible_annotations = true;
                if parse_invisible_annotations(&pool, attr_bytes) {
                    suppress_truly_random = true;
                }
            }
            _ => {}
        }
    }

    Some(ParsedClass {
        this_class,
        source_file,
        outer_class,
        has_outer_method,
        has_invisible_annotations,
        suppress_truly_random,
        suppressed_fields,
        methods,
    })
}

fn is_interesting_utf8(s: &[u8]) -> bool {
    matches!(
        s,
        b"forName"
            | b"javax/crypto/KeyGenerator"
            | b"java/security/KeyPairGenerator"
            | b"javax/crypto/KeyAgreement"
            | b"java/security/SecureRandom"
            | b"javax/net/ssl/SSLEngine"
            | b"javax/crypto/Signature"
            | b"javax/crypto/Cipher"
    )
}

/// Parses `RuntimeInvisibleAnnotations` and returns `true` if any annotation suppresses
/// `TrulyRandom` (matching `LintDriver.isSuppressed(ISSUE, annotations, false)`).
fn parse_invisible_annotations(pool: &Pool, bytes: &[u8]) -> bool {
    let mut c = Cur { d: bytes, p: 0 };
    let Some(num) = c.u2() else { return false };
    for _ in 0..num {
        let Some(type_idx) = c.u2() else { return false };
        let Some(num_pairs) = c.u2() else { return false };
        let is_suppress_lint = pool.utf8_bytes(type_idx).is_some_and(|d| d.ends_with(b"/SuppressLint;"));
        for _ in 0..num_pairs {
            let Some(elem_name_idx) = c.u2() else { return false };
            if is_suppress_lint && pool.utf8_bytes(elem_name_idx) == Some(b"value") {
                if check_suppress_value(pool, &mut c) {
                    return true;
                }
            } else if skip_element_value(&mut c, 0).is_none() {
                return false;
            }
        }
    }
    false
}

fn check_suppress_value(pool: &Pool, c: &mut Cur) -> bool {
    let Some(tag) = c.u1() else { return false };
    match tag {
        b's' => {
            let Some(idx) = c.u2() else { return false };
            pool.utf8(idx).is_some_and(|v| matches_truly_random(&v))
        }
        b'[' => {
            let Some(len) = c.u2() else { return false };
            let mut matched = false;
            for _ in 0..len {
                let Some(elem_tag) = c.u1() else { return matched };
                if elem_tag == b's' {
                    let Some(idx) = c.u2() else { return matched };
                    if !matched && pool.utf8(idx).is_some_and(|v| matches_truly_random(&v)) {
                        matched = true;
                    }
                } else {
                    // Rewind 1 byte and skip generic element_value.
                    c.p -= 1;
                    if skip_element_value(c, 1).is_none() {
                        return matched;
                    }
                }
            }
            matched
        }
        _ => {
            c.p -= 1;
            let _ = skip_element_value(c, 0);
            false
        }
    }
}

fn skip_element_value(c: &mut Cur, depth: u32) -> Option<()> {
    if depth > 32 {
        return None;
    }
    match c.u1()? {
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b's' | b'c' => {
            c.take(2)?;
            Some(())
        }
        b'e' => {
            c.take(4)?;
            Some(())
        }
        b'@' => {
            c.take(2)?;
            let pairs = c.u2()?;
            for _ in 0..pairs {
                c.take(2)?;
                skip_element_value(c, depth + 1)?;
            }
            Some(())
        }
        b'[' => {
            let count = c.u2()?;
            for _ in 0..count {
                skip_element_value(c, depth + 1)?;
            }
            Some(())
        }
        _ => None,
    }
}

fn matches_truly_random(id: &str) -> bool {
    id.eq_ignore_ascii_case("all")
        || id.eq_ignore_ascii_case("TrulyRandom")
        || id.eq_ignore_ascii_case("AndroidLintTrulyRandom")
        || id.eq_ignore_ascii_case("Security")
}

fn parse_code(pool: &Pool, bytes: &[u8]) -> Option<(Vec<Insn>, Vec<(u16, u16)>)> {
    let mut c = Cur { d: bytes, p: 0 };
    let _max_stack = c.u2()?;
    let _max_locals = c.u2()?;
    let code_len = c.u4()? as usize;
    let code = c.take(code_len)?;
    let exc_len = c.u2()? as usize;
    c.take(exc_len.checked_mul(8)?)?;
    let attr_count = c.u2()? as usize;
    let mut line_numbers: Vec<(u16, u16)> = Vec::new();
    for _ in 0..attr_count {
        let attr_name = c.u2()?;
        let attr_len = c.u4()? as usize;
        let attr_bytes = c.take(attr_len)?;
        if pool.utf8_bytes(attr_name) == Some(b"LineNumberTable") {
            let mut lc = Cur { d: attr_bytes, p: 0 };
            if let Some(n) = lc.u2() {
                for _ in 0..n {
                    let (Some(start_pc), Some(line)) = (lc.u2(), lc.u2()) else { break };
                    line_numbers.push((start_pc, line));
                }
            }
        }
    }
    let insns = decode_bytecode(pool, code)?;
    Some((insns, line_numbers))
}

fn decode_bytecode(pool: &Pool, code: &[u8]) -> Option<Vec<Insn>> {
    let mut out = Vec::new();
    let mut pc = 0usize;
    while pc < code.len() {
        let op = code[pc];
        match op {
            // 1-byte opcodes
            0x00..=0x0F | 0x1A..=0x35 | 0x3B..=0x83 | 0x85..=0x98 | 0xAC..=0xB1 | 0xBE..=0xBF | 0xC2..=0xC3 | 0xCA | 0xFE..=0xFF => {
                out.push(Insn::Other(op));
                pc += 1;
            }
            // LDC (1-byte cp index)
            OP_LDC => {
                let idx = *code.get(pc + 1)? as u16;
                if pool.string_const(idx) == Some(NATIVE_CRYPTO.as_bytes()) {
                    out.push(Insn::LdcNativeCrypto);
                } else {
                    out.push(Insn::Other(op));
                }
                pc += 2;
            }
            // LDC_W (2-byte cp index)
            OP_LDC_W => {
                let b = code.get(pc + 1..pc + 3)?;
                let idx = u16::from_be_bytes([b[0], b[1]]);
                if pool.string_const(idx) == Some(NATIVE_CRYPTO.as_bytes()) {
                    out.push(Insn::LdcNativeCrypto);
                } else {
                    out.push(Insn::Other(op));
                }
                pc += 3;
            }
            // Other 2-byte opcodes
            0x10 | 0x15..=0x19 | 0x36..=0x3A | 0xA9 | 0xBC => {
                code.get(pc + 1)?;
                out.push(Insn::Other(op));
                pc += 2;
            }
            // Field instructions (3 bytes)
            OP_GETSTATIC..=OP_PUTFIELD => {
                let b = code.get(pc + 1..pc + 3)?;
                let idx = u16::from_be_bytes([b[0], b[1]]);
                if let Some((owner, name, _)) = pool.member_ref(idx, &[9]) {
                    out.push(Insn::Field { owner, name });
                } else {
                    out.push(Insn::Other(op));
                }
                pc += 3;
            }
            // invokevirtual, invokespecial, invokestatic (3 bytes)
            OP_INVOKEVIRTUAL..=OP_INVOKESTATIC => {
                let b = code.get(pc + 1..pc + 3)?;
                let idx = u16::from_be_bytes([b[0], b[1]]);
                if let Some((owner, name, desc)) = pool.member_ref(idx, &[10, 11]) {
                    if is_kept_call(op, &owner, &name) {
                        out.push(Insn::Method { pc: pc as u32, opcode: op, owner, name, desc });
                    } else {
                        out.push(Insn::Other(op));
                    }
                } else {
                    out.push(Insn::Other(op));
                }
                pc += 3;
            }
            // invokeinterface (5 bytes)
            OP_INVOKEINTERFACE => {
                let b = code.get(pc + 1..pc + 5)?;
                let idx = u16::from_be_bytes([b[0], b[1]]);
                if let Some((owner, name, desc)) = pool.member_ref(idx, &[11, 10]) {
                    if is_kept_call(op, &owner, &name) {
                        out.push(Insn::Method { pc: pc as u32, opcode: op, owner, name, desc });
                    } else {
                        out.push(Insn::Other(op));
                    }
                } else {
                    out.push(Insn::Other(op));
                }
                pc += 5;
            }
            // Other 3-byte opcodes
            0x11 | 0x14 | 0x84 | 0x99..=0xA8 | 0xBB | 0xBD | 0xC0..=0xC1 | 0xC6..=0xC7 => {
                code.get(pc + 1..pc + 3)?;
                out.push(Insn::Other(op));
                pc += 3;
            }
            // 4-byte opcode: multianewarray
            0xC5 => {
                code.get(pc + 1..pc + 4)?;
                out.push(Insn::Other(op));
                pc += 4;
            }
            // Other 5-byte opcodes: invokedynamic, goto_w, jsr_w
            0xBA | 0xC8..=0xC9 => {
                code.get(pc + 1..pc + 5)?;
                out.push(Insn::Other(op));
                pc += 5;
            }
            // tableswitch
            0xAA => {
                let aligned = (pc + 4) & !3;
                let hdr = code.get(aligned..aligned.checked_add(12)?)?;
                let low = i32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
                let high = i32::from_be_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]);
                if high < low {
                    return None;
                }
                let count = (high as i64 - low as i64 + 1) as usize;
                let end = aligned.checked_add(12)?.checked_add(count.checked_mul(4)?)?;
                if end > code.len() {
                    return None;
                }
                out.push(Insn::Other(op));
                pc = end;
            }
            // lookupswitch
            0xAB => {
                let aligned = (pc + 4) & !3;
                let hdr = code.get(aligned..aligned.checked_add(8)?)?;
                let npairs = i32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
                if npairs < 0 {
                    return None;
                }
                let end = aligned.checked_add(8)?.checked_add((npairs as usize).checked_mul(8)?)?;
                if end > code.len() {
                    return None;
                }
                out.push(Insn::Other(op));
                pc = end;
            }
            // wide
            0xC4 => {
                let sub = *code.get(pc + 1)?;
                let len = if sub == 0x84 { 6 } else { 4 };
                code.get(pc..pc.checked_add(len)?)?;
                out.push(Insn::Other(sub));
                pc += len;
            }
            // Undefined opcodes
            0xCB..=0xFD => return None,
        }
    }
    Some(out)
}

fn is_kept_call(opcode: u8, owner: &str, name: &str) -> bool {
    is_applicable_owner(owner)
        || (opcode == OP_INVOKESTATIC && owner == JAVA_LANG_CLASS && name == "forName")
        || (opcode == OP_INVOKESPECIAL && name == "<init>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desc_arity_matches_lint() {
        assert_eq!(desc_arity("()V"), 0);
        assert_eq!(desc_arity("(I)V"), 1);
        assert_eq!(desc_arity("(ILjava/security/Key;)V"), 2);
        assert_eq!(desc_arity("(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V"), 3);
        assert_eq!(desc_arity("(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;Ljava/security/SecureRandom;)V"), 4);
        assert_eq!(desc_arity("(ILjava/security/cert/Certificate;)V"), 2);
    }

    #[test]
    fn test_class_path_distinguishes_package_from_variant() {
        assert!(!is_test_class_path("bin/classes/test/pkg/Foo.class", "test/pkg/Foo"));
        assert!(!is_test_class_path("build/classes/test/pkg/Foo.class", "test/pkg/Foo"));
        assert!(!is_test_class_path("build/classes/java/main/test/pkg/Foo.class", "test/pkg/Foo"));
        assert!(!is_test_class_path("build/tmp/kotlin-classes/debug/test/pkg/Foo.class", "test/pkg/Foo"));
        assert!(is_test_class_path("build/classes/java/test/com/example/FooTest.class", "com/example/FooTest"));
        assert!(is_test_class_path("build/classes/kotlin/androidTest/com/example/FooTest.class", "com/example/FooTest"));
        assert!(is_test_class_path("build/tmp/kotlin-classes/debugUnitTest/com/example/FooTest.class", "com/example/FooTest"));
        assert!(is_test_class_path("build/tmp/kotlin-classes/debugAndroidTest/com/example/FooTest.class", "com/example/FooTest"));
        assert!(is_test_class_path("build/tmp/kotlin-classes/testDebug/com/example/FooTest.class", "com/example/FooTest"));
        assert!(is_test_class_path("build/classes/java/testFixtures/com/example/Helper.class", "com/example/Helper"));
    }

    #[test]
    fn location_search_matches_lint() {
        let src = "package test.pkg\nclass T {\n    fun f() {\n        val r = SecureRandom()\n    }\n}\n";
        assert_eq!(location_for_line(src, 4, "SecureRandom", true), (4, 17));
        assert_eq!(location_for_line(src, 4, "notFound", false), (4, 0));
        assert_eq!(location_for_line(src, 99, "SecureRandom", true), (0, 0));

        // Constructor `super()` alias.
        let sub = "class MySR : SecureRandom {\n    constructor() : super()\n}\n";
        assert_eq!(location_for_line(sub, 2, "SecureRandom", true), (2, 21));

        // UTF-16 column count with supplementary char (2 UTF-16 code units).
        let emoji = "val x = \"😀\"; SecureRandom()\n";
        assert_eq!(location_for_line(emoji, 1, "SecureRandom", true), (1, 15));
    }

    #[test]
    fn line_number_lookup_back_then_forward() {
        let table = [(4u16, 10u16), (4u16, 11u16), (10u16, 15u16)];
        // Before first entry -> searches forward to first entry at pc=4 (line 10).
        assert_eq!(find_line_number(&table, 0), Some(10));
        // At pc=4 -> searches backward, hits last entry at pc=4 (line 11).
        assert_eq!(find_line_number(&table, 4), Some(11));
        // Between 4 and 10 -> hits pc=4 (line 11).
        assert_eq!(find_line_number(&table, 7), Some(11));
        // At or after 10 -> hits pc=10 (line 15).
        assert_eq!(find_line_number(&table, 12), Some(15));
        assert_eq!(find_line_number(&[], 0), None);
    }

    #[test]
    fn suppress_matching() {
        assert!(matches_truly_random("all"));
        assert!(matches_truly_random("ALL"));
        assert!(matches_truly_random("TrulyRandom"));
        assert!(matches_truly_random("trulyrandom"));
        assert!(matches_truly_random("AndroidLintTrulyRandom"));
        assert!(matches_truly_random("Security"));
        assert!(!matches_truly_random("SecureRandom"));
    }

    /// Builds a minimal valid `.class` file with one method calling `owner.name(desc)` preceded by
    /// `prefix_code`, to verify the bytecode parser on synthetic cases (e.g. `javax/crypto/Signature`).
    fn synthetic_class(class_name: &str, owner: &str, name: &str, desc: &str, invoke_op: u8, prefix_code: &[u8]) -> Vec<u8> {
        let mut cp: Vec<Vec<u8>> = Vec::new();
        fn add_utf8(cp: &mut Vec<Vec<u8>>, s: &str) -> u16 {
            let mut e = vec![1u8];
            e.extend_from_slice(&(s.len() as u16).to_be_bytes());
            e.extend_from_slice(s.as_bytes());
            cp.push(e);
            cp.len() as u16
        }
        fn add_class(cp: &mut Vec<Vec<u8>>, u: u16) -> u16 {
            let mut e = vec![7u8];
            e.extend_from_slice(&u.to_be_bytes());
            cp.push(e);
            cp.len() as u16
        }
        fn add_nat(cp: &mut Vec<Vec<u8>>, n: u16, d: u16) -> u16 {
            let mut e = vec![12u8];
            e.extend_from_slice(&n.to_be_bytes());
            e.extend_from_slice(&d.to_be_bytes());
            cp.push(e);
            cp.len() as u16
        }
        fn add_mref(cp: &mut Vec<Vec<u8>>, c: u16, nat: u16) -> u16 {
            let mut e = vec![10u8];
            e.extend_from_slice(&c.to_be_bytes());
            e.extend_from_slice(&nat.to_be_bytes());
            cp.push(e);
            cp.len() as u16
        }

        let this_u = add_utf8(&mut cp, class_name);
        let this_c = add_class(&mut cp, this_u);
        let obj_u = add_utf8(&mut cp, "java/lang/Object");
        let obj_c = add_class(&mut cp, obj_u);
        let m_name = add_utf8(&mut cp, "run");
        let m_desc = add_utf8(&mut cp, "()V");
        let code_u = add_utf8(&mut cp, "Code");
        let owner_u = add_utf8(&mut cp, owner);
        let owner_c = add_class(&mut cp, owner_u);
        let call_n = add_utf8(&mut cp, name);
        let call_d = add_utf8(&mut cp, desc);
        let call_nat = add_nat(&mut cp, call_n, call_d);
        let call_ref = add_mref(&mut cp, owner_c, call_nat);

        let mut code = prefix_code.to_vec();
        code.push(invoke_op);
        code.extend_from_slice(&call_ref.to_be_bytes());
        if invoke_op == OP_INVOKEINTERFACE {
            code.extend_from_slice(&[1, 0]);
        }
        code.push(0xB1); // return

        let mut out = Vec::new();
        out.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes()); // minor
        out.extend_from_slice(&52u16.to_be_bytes()); // major
        out.extend_from_slice(&((cp.len() + 1) as u16).to_be_bytes());
        for entry in cp {
            out.extend_from_slice(&entry);
        }
        out.extend_from_slice(&0x0021u16.to_be_bytes()); // public super
        out.extend_from_slice(&this_c.to_be_bytes());
        out.extend_from_slice(&obj_c.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes()); // interfaces
        out.extend_from_slice(&0u16.to_be_bytes()); // fields
        out.extend_from_slice(&1u16.to_be_bytes()); // 1 method
        out.extend_from_slice(&0x0001u16.to_be_bytes()); // public
        out.extend_from_slice(&m_name.to_be_bytes());
        out.extend_from_slice(&m_desc.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes()); // 1 attr (Code)
        out.extend_from_slice(&code_u.to_be_bytes());
        let code_attr_len = 2 + 2 + 4 + code.len() + 2 + 2;
        out.extend_from_slice(&(code_attr_len as u32).to_be_bytes());
        out.extend_from_slice(&4u16.to_be_bytes()); // max_stack
        out.extend_from_slice(&4u16.to_be_bytes()); // max_locals
        out.extend_from_slice(&(code.len() as u32).to_be_bytes());
        out.extend_from_slice(&code);
        out.extend_from_slice(&0u16.to_be_bytes()); // exception table
        out.extend_from_slice(&0u16.to_be_bytes()); // code attrs
        out.extend_from_slice(&0u16.to_be_bytes()); // class attrs
        out
    }

    #[test]
    fn synthetic_javax_crypto_signature_and_malformed_input() {
        let bytes = synthetic_class("test/Sig", "javax/crypto/Signature", "initSign", "(Ljava/security/PrivateKey;)V", OP_INVOKEVIRTUAL, &[0x2A, 0x2B]);
        let cls = parse_class(&bytes).expect("valid synthetic class");
        let mut hit = None;
        let mut ignore = false;
        scan_class(&cls, 0, 16, &[&cls], &mut hit, &mut ignore);
        assert!(!ignore);
        let h = hit.expect("javax/crypto/Signature#initSign must warn");
        assert_eq!(h.owner, "javax/crypto/Signature");
        assert_eq!(h.name, "initSign");

        // Truncated / non-class bytes return None without panicking.
        assert!(parse_class(b"").is_none());
        assert!(parse_class(b"not a class file").is_none());
        assert!(parse_class(&bytes[..bytes.len() / 2]).is_none());
    }
}
