//! lint's `UseKtxDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/UseKtxDetector.kt`.
//! Issues:
//! - UseKtx: Use KTX extension function (kotlin-semantic)
//!
//! lint resolves every call in a Kotlin file and suggests a KTX (androidx.core and friends)
//! replacement in two ways. Kotlin only (the detector itself skips Java).
//!
//! **Calls with an extension equivalent** (`checkMethodExtensions` / `checkCall`): the call must
//! resolve to one overload of one class, its arguments are mapped onto the extension, and when an
//! argument becomes the extension's receiver it must be definitely not null. greenlight ports the
//! entries whose overload the call's shape decides, on a receiver class the file names
//! (`Uri.parse(…)` with `Uri` meaning `android.net.Uri` by the imports, or fully qualified):
//! `Uri.parse` → `toUri`, `TextUtils.getTrimmedLength` / `isDigitsOnly` / `htmlEncode` /
//! `getLayoutDirectionFromLocale`, `HtmlCompat.fromHtml` (four arguments) / `toHtml`,
//! `Bitmap.createBitmap` (three arguments) / `createScaledBitmap`, `ColorDrawable(…)`,
//! `Color.parseColor` / `toArgb`, `Navigation.findNavController`. "Definitely not null" is a
//! type question: greenlight accepts a string template, a number literal, `x!!`, `toString()`, a
//! name the file declares with a non-null type (or initialises with a literal) and a call of a
//! function of the file declared to return a non-null type; anything else is not reported. The
//! entries that need the receiver's or the argument's type (`size()`, `indexOfValue(…) >= 0`,
//! `getChildCount()`, `getVisibility()`, `Color.red(long)` and the like, `BitmapDrawable(…)`, the
//! five-argument `createBitmap`) are not ported.
//!
//! **Open/close blocks** (`checkBlock`): `SharedPreferences.edit()` … `apply()`/`commit()` is
//! ported; `obtainStyledAttributes`/`recycle`, `beginTransaction`/`endTransaction` and
//! `Canvas.save`/`restore` are not (they need the receivers' types throughout the block). lint
//! visits every resolved call of the block around `edit()`: the first `Editor.apply()` or
//! `commit()` after it closes the block, another `SharedPreferences.edit()` before that or a
//! second close after it makes the block not extractable, and so does a later reference to a
//! variable declared inside. greenlight decides each call of the block where the file shows its
//! receiver's type; where a call that could matter (an `edit()`, `apply()` or `commit()` without
//! arguments) cannot be placed, the block is not reported.
//!
//! Both kinds skip a file that already declares (or imports from elsewhere) the extension's name
//! (`definesConflictingSymbol`). lint's `require-present` option (on by default; `lint.xml` may
//! set it) wants the extension's class (`androidx.core.net.UriKt`, ...) on the classpath of the
//! module the file is in (the Android Gradle plugin analyses each module with its own classpath);
//! greenlight looks it up in the module's compile classpaths of `.greenlight/model`, or on the
//! `--classpath` libraries, and reports nothing where it has neither.

use super::tile_service_activity::types::{self, Ty};
use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static USE_KTX: RuleMeta = RuleMeta {
    id: "UseKtx",
    origin: Origin::Lint,
    set: "Productivity",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&USE_KTX];

/// A suggestion, judged in `finish` once the module's classpath is known: `a` = the message,
/// `b` = the class that holds the extension (`require-present` looks for it).
const SUGGESTION: u16 = 1;

/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

const SHARED_PREFERENCES: Ty = Ty {
    simple: b"SharedPreferences",
    fq: "android.content.SharedPreferences",
    fluent: &[],
    class_literal_calls: &[],
    returned_by: &[(b"getSharedPreferences", 2), (b"getDefaultSharedPreferences", 1), (b"getPreferences", 1)],
};

/// `SharedPreferences.Editor`: its methods that return the editor.
const EDITOR: Ty = Ty {
    simple: b"Editor",
    fq: "android.content.SharedPreferences.Editor",
    fluent: &[b"putString", b"putStringSet", b"putInt", b"putLong", b"putFloat", b"putBoolean", b"remove", b"clear"],
    class_literal_calls: &[],
    returned_by: &[],
};

/// One `checkCall` entry greenlight ports: a static method (or constructor) of `class`, with `args`
/// arguments, replaced by `extension` in `package`. `receiver_arg` is the argument that becomes
/// the extension's receiver (`R` in lint's argument mapping), if any.
struct Entry {
    method: &'static [u8],
    class: &'static str,
    args: usize,
    receiver_arg: Option<usize>,
    extension: &'static str,
    package: &'static str,
    extension_class: &'static str,
    property: bool,
    /// The JVM class of the extension, in `package` (`extensionJvmClass`).
    jvm_class: &'static str,
}

#[allow(clippy::too_many_arguments)]
const fn e(
    method: &'static [u8],
    class: &'static str,
    args: usize,
    receiver_arg: Option<usize>,
    extension: &'static str,
    package: &'static str,
    extension_class: &'static str,
    property: bool,
    jvm_class: &'static str,
) -> Entry {
    Entry { method, class, args, receiver_arg, extension, package, extension_class, property, jvm_class }
}

static ENTRIES: &[Entry] = &[
    e(b"parse", "android.net.Uri", 1, Some(0), "toUri", "androidx.core.net", "String", false, "UriKt"),
    e(b"getTrimmedLength", "android.text.TextUtils", 1, Some(0), "trimmedLength", "androidx.core.text", "CharSequence", false, "CharSequenceKt"),
    e(b"isDigitsOnly", "android.text.TextUtils", 1, Some(0), "isDigitsOnly", "androidx.core.text", "CharSequence", false, "CharSequenceKt"),
    e(b"fromHtml", "androidx.core.text.HtmlCompat", 4, Some(0), "parseAsHtml", "androidx.core.text", "String", false, "HtmlKt"),
    e(b"toHtml", "androidx.core.text.HtmlCompat", 2, Some(0), "toHtml", "androidx.core.text", "Spanned", false, "HtmlKt"),
    e(b"htmlEncode", "android.text.TextUtils", 1, Some(0), "htmlEncode", "androidx.core.text", "String", false, "StringKt"),
    e(b"getLayoutDirectionFromLocale", "android.text.TextUtils", 1, Some(0), "layoutDirection", "androidx.core.text", "Locale", true, "LocaleKt"),
    e(b"createBitmap", "android.graphics.Bitmap", 3, None, "createBitmap", "androidx.core.graphics", "", false, "BitmapKt"),
    e(b"createScaledBitmap", "android.graphics.Bitmap", 4, Some(0), "scale", "androidx.core.graphics", "Bitmap", false, "BitmapKt"),
    e(b"ColorDrawable", "android.graphics.drawable.ColorDrawable", 1, Some(0), "toDrawable", "androidx.core.graphics.drawable", "Int", false, "ColorDrawableKt"),
    e(b"parseColor", "android.graphics.Color", 1, Some(0), "toColorInt", "androidx.core.graphics", "String", false, "ColorKt"),
    e(b"toArgb", "android.graphics.Color", 1, Some(0), "toColorInt", "androidx.core.graphics", "Long", false, "ColorKt"),
    e(b"findNavController", "androidx.navigation.Navigation", 2, Some(0), "findNavController", "androidx.navigation", "Activity", false, "ActivityKt"),
    e(b"findNavController", "androidx.navigation.Navigation", 1, Some(0), "findNavController", "androidx.navigation", "View", false, "ViewKt"),
];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let Some(name) = callee_name(f, n) else { return };
        if name == b"edit" {
            check_edit(f, n, out);
            return;
        }
        if !ENTRIES.iter().any(|en| en.method == name) {
            return;
        }
        check_call(f, n, name, out);
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn wants_model(&self) -> bool {
        true
    }

    /// `require-present` looks the extension's class up on the libraries.
    fn reads_classpath(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        if !out.is_enabled(&USE_KTX) {
            return;
        }
        let facts = p.own(SUGGESTION);
        if facts.is_empty() {
            return;
        }
        // Collect distinct KTX extension JVM class paths (`androidx/core/net/UriKt.class`, ...)
        // needed by facts in this run. Each jar/aar archive is scanned at most once across all
        // modules, rather than re-opening hundreds of jars per module.
        let mut class_paths: Vec<Vec<u8>> = Vec::new();
        let mut class_idx: crate::sem::fx::FxMap<&str, usize> = crate::sem::fx::FxMap::default();
        for fact in facts {
            let class = p.str(fact.b);
            if !class_idx.contains_key(class) {
                let mut internal = class.replace('.', "/").into_bytes();
                internal.extend_from_slice(b".class");
                let idx = class_paths.len();
                class_paths.push(internal);
                class_idx.insert(class, idx);
            }
        }
        // Per archive path: bitmask of which entries in `class_paths` it contains (up to 64).
        let mut jar_bits: crate::sem::fx::FxMap<std::path::PathBuf, u64> = crate::sem::fx::FxMap::default();
        // Per `(module, in_test)`: cached library list so `libraries_of` is computed once per module.
        let mut mod_libs: crate::sem::fx::FxMap<(u32, bool), Vec<std::path::PathBuf>> = crate::sem::fx::FxMap::default();
        for fact in facts {
            let class = p.str(fact.b);
            if !require_present(p, fact.file) {
                out.report(&USE_KTX, fact, p.str(fact.a).to_string());
                continue;
            }
            let key = (p.module(fact.file), p.in_test_sources(fact.file));
            let libs = mod_libs.entry(key).or_insert_with(|| libraries_of(p, fact.file));
            if libs.is_empty() {
                continue;
            }
            let idx = class_idx[class];
            if idx < 64 {
                let bit = 1u64 << idx;
                // 1. Check archives already scanned in this run (O(1) per jar).
                let mut found = libs.iter().any(|path| jar_bits.get(path).is_some_and(|&m| m & bit != 0));
                if !found {
                    // 2. Scan likely KTX/core/navigation archives first so we usually hit on jar #1.
                    for pass in 0..2 {
                        for path in libs.iter() {
                            if jar_bits.contains_key(path) {
                                continue;
                            }
                            let likely = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .is_some_and(|n| {
                                    let l = n.to_ascii_lowercase();
                                    l.contains("ktx") || l.contains("core") || l.contains("navigation")
                                });
                            if (pass == 0) != likely {
                                continue;
                            }
                            let mask = scan_jar_for_classes(path, &class_paths);
                            jar_bits.insert(path.clone(), mask);
                            if mask & bit != 0 {
                                found = true;
                                break;
                            }
                        }
                        if found {
                            break;
                        }
                    }
                }
                if found {
                    out.report(&USE_KTX, fact, p.str(fact.a).to_string());
                }
            } else {
                let cp = crate::classpath::Classpath::open_cached(libs, None);
                let (package, simple) = class.rsplit_once('.').unwrap_or(("", class));
                if cp.has_classifier(package, simple) {
                    out.report(&USE_KTX, fact, p.str(fact.a).to_string());
                }
            }
        }
    }
}

/// Scans one archive's central directory (or `classes.jar` inside an `.aar`) for any of `targets`
/// (up to 64 JVM `.class` entry paths) and returns a bitmask of matches.
fn scan_jar_for_classes(path: &std::path::Path, targets: &[Vec<u8>]) -> u64 {
    use crate::classpath::zip::{Store, Zip};
    let Ok(file) = std::fs::File::open(path) else { return 0 };
    let Ok(len) = file.metadata().map(|m| m.len()) else { return 0 };
    let Ok(zip) = Zip::open(Store::File(file, len)) else { return 0 };
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let scan_zip = |z: &Zip, prefix: &[u8]| -> u64 {
        let mut mask = 0u64;
        for (_, name) in z.entries() {
            let Some(rel) = name.strip_prefix(prefix) else { continue };
            for (i, t) in targets.iter().enumerate().take(64) {
                if rel == t.as_slice() {
                    mask |= 1u64 << i;
                }
            }
        }
        mask
    };
    if ext.eq_ignore_ascii_case("aar") {
        let Some((at, _)) = zip.entries().find(|(_, n)| *n == b"classes.jar") else { return 0 };
        let mut inflated = 0u64;
        let Ok(jar_bytes) = zip.read(at, &mut inflated) else { return 0 };
        let Ok(inner) = Zip::open(Store::Mem(jar_bytes)) else { return 0 };
        return scan_zip(&inner, b"");
    }
    let prefix: &[u8] = if ext.eq_ignore_ascii_case("jmod") { b"classes/" } else { b"" };
    scan_zip(&zip, prefix)
}

/// lint's `require-present` option of `UseKtx` for the file's module (`lint.xml`), default true.
fn require_present(p: &Project, file: u32) -> bool {
    p.lint_option(file, "UseKtx", "require-present").is_none_or(|v| v.trim() != "false")
}

/// The libraries a file of the project compiles against, for `require-present`: its module's
/// compile classpaths in the model (the main ones, or all of them for a test source), else the
/// run's `--classpath`. Empty where neither says.
fn libraries_of(p: &Project, file: u32) -> Vec<std::path::PathBuf> {
    if let Some(model) = p.model.as_deref() {
        let dir = if p.modules.is_empty() { "" } else { p.modules.get(p.module(file) as usize).map(String::as_str).unwrap_or("") };
        if let Some(m) = model.find_module(dir).filter(|m| !m.classpaths.is_empty()) {
            let test = p.in_test_sources(file);
            let mut libs: Vec<std::path::PathBuf> = Vec::new();
            for (name, ids) in &m.classpaths {
                if !test && (name.contains("Test") || name.starts_with("test")) {
                    continue;
                }
                for &i in ids {
                    if let Some(a) = model.artifacts.get(i) {
                        if !libs.contains(&a.path) {
                            libs.push(a.path.clone());
                        }
                    }
                }
            }
            libs.sort();
            return libs;
        }
    }
    p.classpath.clone()
}

/// `createMessage`.
fn message(extension_class: &str, extension: &str, property: bool, package: &str) -> String {
    let library = if package.is_empty() || package.starts_with("kotlin.") { "stdlib" } else { "KTX" };
    let kind = if property { "property" } else { "function" };
    if extension_class.is_empty() {
        format!("Use the {library} {kind} `{extension}` instead?")
    } else {
        format!("Use the {library} extension {kind} `{extension_class}.{extension}` instead?")
    }
}

/// A static call (or constructor call) of a ported entry.
fn check_call(f: &KtFile, n: u32, name: &[u8], out: &mut Sink) {
    let tree = f.tree;
    if tree.child(n, K::LambdaArgument).is_some() || tree.child(n, K::TypeArgumentList).is_some() {
        return;
    }
    let args: Vec<u32> = value_args(f, n).collect();
    if args.iter().any(|&a| is_named_arg(f, a) || f.own_token(a, T::Mul).is_some()) {
        return;
    }
    let parent = tree.parent_of(n).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(n));
    // The class the call is on, as written: `Uri.parse(…)`, `android.net.Uri.parse(…)`, or a
    // constructor `ColorDrawable(…)`.
    let entry = ENTRIES.iter().find(|en| {
        if en.method != name || en.args != args.len() {
            return false;
        }
        let ctor = en.class.ends_with(std::str::from_utf8(name).unwrap_or("\u{0}")) && en.class.as_bytes()[en.class.len() - name.len() - 1] == b'.';
        match parent {
            Some(q) => {
                if tree.k(q) != K::DotQualified {
                    return false;
                }
                let recv = tree.first_child(q).unwrap_or(q);
                if ctor {
                    // `android.graphics.drawable.ColorDrawable(…)`.
                    f.text(recv) == &en.class.as_bytes()[..en.class.len() - name.len() - 1]
                } else {
                    match tree.k(recv) {
                        K::NameRef => {
                            let simple = &en.class[en.class.rfind('.').map_or(0, |i| i + 1)..];
                            f.text(recv) == simple.as_bytes() && refers_to(f, f.text(recv), en.class)
                                || imported(f, f.text(recv)).is_some_and(|p| p == en.class.as_bytes())
                        }
                        K::DotQualified => f.text(recv) == en.class.as_bytes(),
                        _ => false,
                    }
                }
            }
            None => ctor && refers_to(f, name, en.class),
        }
    });
    let Some(en) = entry else { return };
    if let Some(r) = en.receiver_arg {
        let Some(x) = arg_expression(f, args[r]) else { return };
        if !definitely_not_null(f, x) {
            return;
        }
    }
    if defines_conflicting_symbol(f, en.extension.as_bytes(), en.package, en.extension) {
        return;
    }
    // `context.getLocation(replacedElement)`: the qualified call, else the call.
    let at = parent.map_or(f.span(n).0, |q| f.span(q).0);
    out.fact(SUGGESTION, n, at, message(en.extension_class, en.extension, en.property, en.package).as_bytes(), format!("{}.{}", en.package, en.jvm_class).as_bytes(), b"", 0);
}

/// `analyze(it) { it.isDefinitelyNotNull }`, where the file decides it.
fn definitely_not_null(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    let e = deparenthesize(f, e);
    match tree.k(e) {
        K::StringTemplate | K::IntConst | K::FloatConst | K::BoolConst | K::CharConst => true,
        K::Postfix => f.op_kind(e) == T::ExclExcl,
        K::This => this_not_null(f, e),
        K::Binary => {
            // `"a" + x` is a `String`.
            f.op_kind(e) == T::Plus && tree.first_child(e).is_some_and(|l| tree.k(deparenthesize(f, l)) == K::StringTemplate)
        }
        K::DotQualified => qualified_parts(f, e).is_some_and(|(_, s)| {
            tree.k(s) == K::Call && callee_name(f, s) == Some(b"toString") && value_args(f, s).next().is_none() && tree.child(s, K::LambdaArgument).is_none()
        }),
        K::Call => {
            // A function of this file declared to return a non-null type.
            let Some(name) = callee_name(f, e) else { return false };
            let Some(fun) = types::resolve_fun(f, e, name) else { return false };
            return_type(f, fun).is_some_and(|t| non_null_type(f, t))
        }
        K::NameRef => {
            let Some(decl) = types::resolve_name(f, e, f.text(e)) else { return false };
            match declared_type(f, decl) {
                Some(t) => non_null_type(f, t),
                None => {
                    // `val s = "…"`: a local or property initialised with a literal.
                    tree.k(decl) == K::Property
                        && f.own_token(decl, T::Var).is_none()
                        && initializer(f, decl).is_some_and(|i| matches!(tree.k(deparenthesize(f, i)), K::StringTemplate | K::IntConst | K::FloatConst))
                }
            }
        }
        _ => false,
    }
}

/// Whether `this` is the instance of an enclosing class or the receiver of an enclosing extension
/// function with a type that is not null (the file must show which: a lambda that may have a
/// receiver of its own, or a label, is not decided).
fn this_not_null(f: &KtFile, this: u32) -> bool {
    let tree = f.tree;
    if tree.child(this, K::LabelQualifier).is_some() {
        return false;
    }
    let mut cur = tree.parent_of(this);
    while let Some(a) = cur {
        match tree.k(a) {
            K::FunctionLiteral if types::lambda_may_hide(f, a, b"this") => return false,
            K::Fun => {
                if let Some(r) = receiver_type(f, a) {
                    return non_null_type(f, r);
                }
            }
            K::Property | K::PropertyAccessor if tree.k(a) == K::PropertyAccessor || !is_local(f, a) => {
                let prop = if tree.k(a) == K::PropertyAccessor { tree.parent_of(a).unwrap_or(a) } else { a };
                if receiver_type(f, prop).is_some() {
                    return false;
                }
            }
            K::Class | K::ObjectDeclaration => return true,
            _ => {}
        }
        cur = tree.parent_of(a);
    }
    false
}

/// Whether a declared type is one the file shows to be not null: no `?`, and a class whose name
/// cannot stand for a nullable type. A type parameter (`T : String?`) may be nullable, and so may
/// a type alias (`typealias Url = String?`), here or in another file of the package: only the
/// standard library's `String`, `CharSequence`, `Int` and `Long`, a class of this file, and a
/// class imported by name from the platform, `java` or `androidx` are taken.
fn non_null_type(f: &KtFile, t: u32) -> bool {
    let tree = f.tree;
    if tree.descendants(t).any(|d| tree.k(d) == K::NullableType) || tree.child(t, K::UserType).is_none() {
        return false;
    }
    let Some(name) = super::view_constructor::written_type_name(f, t) else { return false };
    if name.contains(&b'.') {
        return name.starts_with(b"android.") || name.starts_with(b"java.") || name.starts_with(b"androidx.") || name.starts_with(b"kotlin.");
    }
    // A type parameter of an enclosing declaration.
    let mut cur = tree.parent_of(t);
    while let Some(a) = cur {
        if let Some(list) = tree.child(a, K::TypeParameterList) {
            if tree.children(list).any(|p| f.name(p) == Some(name)) {
                return false;
            }
        }
        cur = tree.parent_of(a);
    }
    if (0..tree.len()).any(|n| tree.k(n) == K::TypeAlias && f.name(n) == Some(name)) {
        return false;
    }
    if ["kotlin.String", "kotlin.CharSequence", "kotlin.Int", "kotlin.Long"].iter().any(|fq| refers_to_type(f, name, fq)) {
        return true;
    }
    if let Some(imp) = imported(f, name) {
        return imp.starts_with(b"android.") || imp.starts_with(b"java.") || imp.starts_with(b"androidx.");
    }
    (0..tree.len()).any(|n| matches!(tree.k(n), K::Class | K::ObjectDeclaration) && f.name(n) == Some(name))
}

/// `definesConflictingSymbol`: an import of the same name from elsewhere, or a non-local function
/// or property of that name in the file.
fn defines_conflicting_symbol(f: &KtFile, symbol: &[u8], package: &str, extension: &str) -> bool {
    for i in imports(f) {
        if i.star {
            continue;
        }
        if i.local_name() == symbol {
            let fq_len = package.len() + 1 + extension.len();
            return !(i.path.len() == fq_len && i.path.starts_with(package.as_bytes()) && i.path[package.len()] == b'.' && i.path.ends_with(extension.as_bytes()));
        }
    }
    if !contains_identifier(f.src, symbol) {
        return false;
    }
    let tree = f.tree;
    (0..tree.len()).any(|n| match tree.k(n) {
        K::Fun => f.name(n) == Some(symbol) && !is_local_decl(f, n),
        K::Property => f.name(n) == Some(symbol) && !is_local(f, n),
        _ => false,
    })
}

fn is_local_decl(f: &KtFile, n: u32) -> bool {
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::ClassBody | K::File | K::Script => return false,
            K::Block | K::FunctionLiteral | K::Fun | K::PropertyAccessor | K::ClassInitializer | K::SecondaryConstructor => return true,
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    false
}

/// `containsIdentifier`: the name, not as part of a longer identifier.
fn contains_identifier(src: &[u8], id: &[u8]) -> bool {
    let part = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80;
    let mut i = 0;
    while i + id.len() <= src.len() {
        if &src[i..i + id.len()] == id && (i == 0 || !part(src[i - 1])) && (i + id.len() == src.len() || !part(src[i + id.len()])) {
            return true;
        }
        i += 1;
    }
    false
}

/// What a call in the block around `edit()` is, as far as the file says.
#[derive(Clone, Copy, PartialEq)]
enum Role {
    /// `SharedPreferences.edit()`.
    Start,
    /// `SharedPreferences.Editor.apply()` / `commit()`.
    Close,
    /// Neither.
    Other,
    /// Could be either: the block cannot be decided.
    Unknown,
}

fn role(f: &KtFile, call: u32) -> Role {
    let tree = f.tree;
    let Some(name) = callee_name(f, call) else { return Role::Other };
    let plain = value_args(f, call).next().is_none() && tree.child(call, K::LambdaArgument).is_none() && tree.child(call, K::ValueArgumentList).is_some();
    let (ty, role) = match name {
        b"edit" if plain => (&SHARED_PREFERENCES, Role::Start),
        b"apply" | b"commit" if plain => (&EDITOR, Role::Close),
        _ => return Role::Other,
    };
    let Some(q) = tree.parent_of(call).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(call)) else {
        return Role::Unknown;
    };
    let recv = tree.first_child(q).unwrap_or(q);
    let known = match role {
        Role::Close => is_editor(f, recv, 0),
        _ => types::has_type(f, recv, ty, 0),
    };
    if known {
        role
    } else {
        Role::Unknown
    }
}

/// Whether the file shows an expression to be a `SharedPreferences.Editor`: an edit chain, or a
/// name declared with that type or initialised with one.
fn is_editor(f: &KtFile, e: u32, depth: u32) -> bool {
    let tree = f.tree;
    let e = deparenthesize(f, e);
    if is_edit_chain(f, e) {
        return true;
    }
    if depth > 4 || tree.k(e) != K::NameRef {
        return false;
    }
    let Some(decl) = types::resolve_name(f, e, f.text(e)) else { return false };
    if let Some(t) = declared_type(f, decl) {
        let Some(name) = super::view_constructor::written_type_name(f, t) else { return false };
        return match name.strip_suffix(b".Editor") {
            Some(outer) if !outer.contains(&b'.') => refers_to_type(f, outer, "android.content.SharedPreferences"),
            Some(outer) => outer == b"android.content.SharedPreferences",
            None => !name.contains(&b'.') && imported(f, name) == Some(&b"android.content.SharedPreferences.Editor"[..]),
        };
    }
    tree.k(decl) == K::Property && initializer(f, decl).is_some_and(|i| is_editor(f, i, depth + 1))
}

/// Whether an expression is `prefs.edit()` followed by the editor's own methods or `apply {}`.
fn is_edit_chain(f: &KtFile, e: u32) -> bool {
    let tree = f.tree;
    let e = deparenthesize(f, e);
    if !matches!(tree.k(e), K::DotQualified | K::SafeQualified) {
        return false;
    }
    let Some((recv, sel)) = qualified_parts(f, e) else { return false };
    if tree.k(sel) != K::Call {
        return false;
    }
    match callee_name(f, sel) {
        Some(b"edit") => role(f, sel) == Role::Start,
        Some(b"apply") | Some(b"also") if tree.child(sel, K::LambdaArgument).is_some() && value_args(f, sel).next().is_none() => is_edit_chain(f, recv),
        Some(m) if EDITOR.fluent.contains(&m) => is_edit_chain(f, recv),
        _ => false,
    }
}

/// `checkBlock` for `SharedPreferences.edit()`.
fn check_edit(f: &KtFile, start: u32, out: &mut Sink) {
    let tree = f.tree;
    if role(f, start) != Role::Start {
        return;
    }
    let q = tree.parent_of(start).unwrap_or(start);
    // `findVariable`: the local variable the qualified chain initialises, if any.
    let mut top = q;
    while let Some(p) = tree.parent_of(top) {
        if matches!(tree.k(p), K::DotQualified | K::SafeQualified) && (tree.first_child(p) == Some(top) || tree.last_child(p) == Some(top)) {
            top = p;
        } else {
            break;
        }
    }
    let variable = tree.parent_of(top).filter(|&p| tree.k(p) == K::Property && is_local(f, p) && initializer(f, p) == Some(top));
    // `getParentOfType<UBlockExpression>(true)`: UAST gives a function with an expression body a
    // block of its own (`{ return … }`).
    let Some(block) = tree.ancestor(start, &[K::Block, K::Fun, K::PropertyAccessor]) else { return };
    if tree.k(block) != K::Block && body_block(f, block).is_some() {
        return;
    }
    // `getParentOfType<UParenthesizedExpression>() != null`: anywhere up.
    if tree.ancestor(start, &[K::Parenthesized]).is_some() {
        return;
    }
    // The scoping function right on the result of `edit()`: `prefs.edit().apply { … }`.
    let mut scoping: Option<&[u8]> = None;
    if let Some(pp) = tree.parent_of(q) {
        if matches!(tree.k(pp), K::DotQualified | K::SafeQualified) && tree.first_child(pp) == Some(q) {
            if let Some(sel) = tree.last_child(pp).filter(|&s| tree.k(s) == K::Call) {
                if let Some(n) = callee_name(f, sel).filter(|n| matches!(*n, b"let" | b"run" | b"with" | b"apply" | b"also" | b"takeIf" | b"takeUnless")) {
                    scoping = Some(n);
                }
            }
        }
    } else {
        return;
    }
    match scoping {
        None => {}
        // `scopingFunction.methodName == "also"`: no fix, no report.
        Some(b"also") => return,
        // The fix needs the scoping call's lambda right after a `.`.
        Some(b"apply") => {
            let pp = tree.parent_of(q).unwrap_or(q);
            let sel = tree.last_child(pp).unwrap_or(pp);
            let lambda_last = tree.child(sel, K::LambdaArgument).is_some()
                || value_args(f, sel).last().and_then(|a| arg_expression(f, a)).is_some_and(|x| tree.k(x) == K::Lambda);
            if tree.k(pp) != K::DotQualified || !lambda_last {
                return;
            }
        }
        // `let`, `run`, `takeIf`, …: the close may sit inside the lambda; not ported.
        Some(_) => return,
    }
    let var_block = variable.and_then(|v| tree.parent_of(v)).filter(|&b| tree.k(b) == K::Block);
    let range = tree.descendants(block);
    let mut target: Option<u32> = None;
    // Locals declared between the start and the close.
    let mut locals: Vec<&[u8]> = Vec::new();
    if let Some(v) = variable {
        locals.extend(f.name(v));
    }
    for n in range {
        if n <= start {
            continue;
        }
        match tree.k(n) {
            K::Property | K::DestructuringEntry if target.is_none() => {
                if tree.k(n) == K::DestructuringEntry || is_local(f, n) {
                    locals.extend(f.name(n));
                }
            }
            K::NameRef => {
                // A reference after the close to a variable of the block: not extractable. A
                // reference by the same name may be another declaration; either way greenlight
                // cannot report it.
                if let Some(t) = target {
                    if n >= tree.end[t as usize] && !is_callee(f, n) && locals.contains(&f.text(n)) {
                        return;
                    }
                }
            }
            K::Call => {
                let r = role(f, n);
                if r == Role::Other {
                    continue;
                }
                match target {
                    None => {
                        if r == Role::Start || r == Role::Unknown && callee_name(f, n) == Some(b"edit") {
                            // Another `edit()` before the close: not extractable.
                            return;
                        }
                        // A close; with a variable, only one written in the variable's block.
                        if variable.is_some() && nearest_block(f, n) != var_block {
                            continue;
                        }
                        if r == Role::Unknown {
                            return;
                        }
                        let parent = tree.parent_of(n).filter(|&p| matches!(tree.k(p), K::DotQualified | K::SafeQualified) && tree.last_child(p) == Some(n));
                        let chained = parent.is_some_and(|p| start > p && start < tree.end[p as usize]);
                        if !chained {
                            match same_block_parent(f, start, n) {
                                Some(true) => {}
                                Some(false) => continue,
                                None => return,
                            }
                        }
                        if !chained && scoping.is_some() {
                            return;
                        }
                        target = Some(n);
                    }
                    Some(_) => {
                        if r == Role::Start {
                            continue;
                        }
                        if variable.is_some() && nearest_block(f, n) != var_block {
                            continue;
                        }
                        // A second close: not extractable (or, unknown, not decidable).
                        if r == Role::Close || callee_name(f, n) != Some(b"edit") {
                            return;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if target.is_none() {
        return;
    }
    if defines_conflicting_symbol(f, b"edit", "androidx.core.content", "edit") {
        return;
    }
    // `getCallLocation(startCall, includeReceiver = true, includeArguments = true)`.
    out.fact(SUGGESTION, start, f.span(q).0, message("SharedPreferences", "edit", false, "androidx.core.content.edit").as_bytes(), b"androidx.core.content.SharedPreferencesKt", b"", 0);
}

fn is_callee(f: &KtFile, name_ref: u32) -> bool {
    f.tree.parent_of(name_ref).is_some_and(|p| f.tree.k(p) == K::Call && f.tree.first_child(p) == Some(name_ref))
}

/// `getParentOfType(UBlockExpression::class.java, true, UIfExpression::class.java,
/// USwitchExpression::class.java)`: the nearest block, unless an `if` or `when` comes first.
fn nearest_block(f: &KtFile, n: u32) -> Option<u32> {
    let mut p = f.tree.parent_of(n);
    while let Some(a) = p {
        match f.tree.k(a) {
            K::Block => return Some(a),
            K::If | K::When => return None,
            _ => {}
        }
        p = f.tree.parent_of(a);
    }
    None
}

/// `parentBlock`: the nearest block, `if`, `when` or loop; a lambda passed to `let`, `run` or
/// `with` is looked through. `Err` where greenlight's tree and UAST may not agree (the body of a
/// `when` branch).
fn parent_block(f: &KtFile, n: u32) -> Result<Option<u32>, ()> {
    let tree = f.tree;
    let mut p = tree.parent_of(n);
    while let Some(a) = p {
        match tree.k(a) {
            K::Block | K::If | K::When | K::For | K::While | K::DoWhile => {
                if tree.k(a) == K::Block && tree.parent_of(a).is_some_and(|x| tree.k(x) == K::WhenEntry) {
                    return Err(());
                }
                if tree.k(a) == K::Block {
                    if let Some(call) = lambda_call(f, a) {
                        if matches!(callee_name(f, call), Some(b"let") | Some(b"run") | Some(b"with")) {
                            p = tree.parent_of(call);
                            continue;
                        }
                    }
                }
                return Ok(Some(a));
            }
            _ => {}
        }
        p = tree.parent_of(a);
    }
    Ok(None)
}

/// The call a block is the lambda body of, if it is one.
fn lambda_call(f: &KtFile, block: u32) -> Option<u32> {
    let tree = f.tree;
    let fl = tree.parent_of(block).filter(|&x| tree.k(x) == K::FunctionLiteral)?;
    let lambda = tree.parent_of(fl).filter(|&x| tree.k(x) == K::Lambda)?;
    let mut a = tree.parent_of(lambda)?;
    while matches!(tree.k(a), K::LambdaArgument | K::ValueArgument | K::ValueArgumentList | K::Labeled | K::Annotated) {
        a = tree.parent_of(a)?;
    }
    (tree.k(a) == K::Call).then_some(a)
}

/// `sameBlockParent`: the same parent block, or the close in a `try` (or its `finally`) directly
/// in the start's block. `None`: not decidable here.
fn same_block_parent(f: &KtFile, start: u32, end: u32) -> Option<bool> {
    let tree = f.tree;
    let (Ok(sp), Ok(tp)) = (parent_block(f, start), parent_block(f, end)) else { return None };
    let (Some(sp), Some(tp)) = (sp, tp) else { return Some(false) };
    if sp == tp {
        return Some(true);
    }
    let mut parent = tree.parent_of(tp);
    if let Some(x) = parent.filter(|&x| tree.k(x) == K::Finally) {
        parent = tree.parent_of(x);
    }
    Some(parent.is_some_and(|t| tree.k(t) == K::Try && tree.parent_of(t) == Some(sp)))
}
