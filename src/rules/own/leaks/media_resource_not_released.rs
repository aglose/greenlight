//! A media object (`MediaPlayer`, `MediaRecorder`, `MediaExtractor`, `MediaMuxer`, `MediaCodec`,
//! `AudioRecord`, `AudioTrack`, `SoundPool`, `ToneGenerator`, an audio effect, `Visualizer`) or a
//! started `HandlerThread`, made in a function and left there without `release()` (`quit()`): it
//! holds a native resource (a codec, an audio session, a running thread) until the garbage
//! collector gets to it, if ever.
//!
//! Two shapes:
//! - a local `val x = <acquisition>` whose every use is the receiver of a member call or a
//!   property read (`x.start()`, `x.name`) in the same function, with no lambda, object or
//!   callable reference among that call's arguments, not inside a lambda, object or local
//!   function, and not a release (`release`, `quit`, `quitSafely`, `close`, `use`); for a
//!   `HandlerThread`, started (`x.start()`) and whose looper or handler is not read
//!   (`looper`, `threadHandler`: a `Handler` on it can quit it). lint's data-flow analysis
//!   (`rules::lint::dataflow`, as `Recycle` uses it) must find no escape and nothing uncertain;
//! - a statement that makes one and only calls members on it, its value discarded
//!   (`HandlerThread("x").start()`, `SoundPool.Builder().build().load(…)`), not the last statement
//!   of a block (its value may be the block's).
//!
//! Silent wherever the enclosing function (with its lambdas and local functions) names `release`,
//! `quit`, `quitSafely`, `close` or `use` at all, where a call does not resolve, and for a
//! project subclass of these classes. Test sources are looked at (a device test that holds a codec
//! exhausts real hardware instances).
//!
//! None of these classes implements `AutoCloseable` (android-35, `javap`): detekt's
//! `MissingUseCall` does not meet them, and lint's `Recycle` covers other classes (`TypedArray`,
//! `Cursor`, `Parcel`, `SurfaceTexture`, animators…).
//!
//! Deviations from the reviewed specification:
//! - A project subclass of a table class (`class MyPlayer : MediaPlayer()`) is not reported: its
//!   own `release`/`finalize` would need reading, and silence is the safe side.
//! - `android.media.audiofx.Visualizer` is not an `AudioEffect` (javap); it is in the table as a
//!   class of its own, with `release`.
//! - The discarded shape is also held to "no release name in the function".

use crate::rules::lint::dataflow::{self, EscapeTracker, ResolvedRef, VarId};
use crate::rules::own::prelude::*;
use crate::sem::name_b;

pub static META: RuleMeta = RuleMeta {
    id: "MediaResourceNotReleased",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "Release media codecs, players, recorders and handler threads you create.",
    rationale: "These classes hold native resources: hardware codec instances, audio sessions, a running looper thread. Their documentation requires an explicit `release()` (or `quit()`), and garbage collection reclaims them late or never. MediaCodec, for example: \"When you are done using a codec, you must release it by calling `release()`\" (https://developer.android.com/reference/android/media/MediaCodec). MediaPlayer: \"It is also recommended that once a MediaPlayer object is no longer being used, call `release()` immediately\" (https://developer.android.com/reference/android/media/MediaPlayer). A `HandlerThread` keeps running until `quit()`/`quitSafely()`.",
    how_to_fix: "Decide who owns the object. If it is used only within this function, wrap the code that uses it in `try { … } finally { x.release() }` (`quitSafely()` for a `HandlerThread`). If it must outlive the function, store it in a property of the owning component and release it in that component's teardown (`onDestroy`, `onCleared`, `onDispose`). Do not rely on finalizers.",
    before: "import android.media.MediaExtractor\nimport android.media.MediaFormat\n\nfun durationMs(path: String): Long {\n    val extractor = MediaExtractor()\n    extractor.setDataSource(path)\n    return extractor.getTrackFormat(0).getLong(MediaFormat.KEY_DURATION) / 1000\n}\n",
    after: "import android.media.MediaExtractor\nimport android.media.MediaFormat\n\nfun durationMs(path: String): Long {\n    val extractor = MediaExtractor()\n    try {\n        extractor.setDataSource(path)\n        return extractor.getTrackFormat(0).getLong(MediaFormat.KEY_DURATION) / 1000\n    } finally {\n        extractor.release()\n    }\n}\n",
    autofix: Autofix::Suggested,
    heuristic: false,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

/// Names that release (or may release) the object: one anywhere in the function is silence.
const RELEASING: &[&[u8]] = &[b"close", b"quit", b"quitSafely", b"release", b"use"];

/// The names an acquisition call can have (constructors, static factories, builders' `build`).
const ACQUIRING: &[&[u8]] = &[
    b"AudioRecord", b"AudioTrack", b"BassBoost", b"DynamicsProcessing", b"EnvironmentalReverb", b"Equalizer", b"HandlerThread", b"LoudnessEnhancer", b"MediaExtractor",
    b"MediaMuxer", b"MediaPlayer", b"MediaRecorder", b"PresetReverb", b"SoundPool", b"ToneGenerator", b"Virtualizer", b"Visualizer", b"build", b"create",
    b"createByCodecName", b"createDecoderByType", b"createEncoderByType",
];

/// Classes made by their constructors.
const BY_CONSTRUCTOR: &[&str] = &[
    "android.media.AudioRecord",
    "android.media.AudioTrack",
    "android.media.MediaExtractor",
    "android.media.MediaMuxer",
    "android.media.MediaPlayer",
    "android.media.MediaRecorder",
    "android.media.SoundPool",
    "android.media.ToneGenerator",
    "android.media.audiofx.BassBoost",
    "android.media.audiofx.DynamicsProcessing",
    "android.media.audiofx.EnvironmentalReverb",
    "android.media.audiofx.Equalizer",
    "android.media.audiofx.LoudnessEnhancer",
    "android.media.audiofx.PresetReverb",
    "android.media.audiofx.Virtualizer",
    "android.media.audiofx.Visualizer",
    "android.os.HandlerThread",
];

/// Static factories: (class, method).
const BY_FACTORY: &[(&str, &str)] = &[
    ("android.media.MediaCodec", "createByCodecName"),
    ("android.media.MediaCodec", "createDecoderByType"),
    ("android.media.MediaCodec", "createEncoderByType"),
    ("android.media.MediaPlayer", "create"),
    ("android.media.audiofx.AcousticEchoCanceler", "create"),
    ("android.media.audiofx.AutomaticGainControl", "create"),
    ("android.media.audiofx.NoiseSuppressor", "create"),
];

/// Builders: (builder class, the class it builds).
const BY_BUILDER: &[(&str, &str)] = &[
    ("android.media.AudioRecord.Builder", "android.media.AudioRecord"),
    ("android.media.AudioTrack.Builder", "android.media.AudioTrack"),
    ("android.media.SoundPool.Builder", "android.media.SoundPool"),
];

const HANDLER_THREAD: &str = "android.os.HandlerThread";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Call]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        if !callee_name(f, n).is_some_and(|c| ACQUIRING.contains(&name_b(c))) {
            return;
        }
        // The acquisition as an expression: `MediaPlayer()`, `MediaPlayer.create(…)`,
        // `AudioTrack.Builder().build()`, `android.media.MediaPlayer()`.
        let e = match tree.parent_of(n) {
            Some(q) if matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.last_child(q) == Some(n) => q,
            _ => n,
        };
        // Cheap syntax next: a declaration or a statement, and no release name in the function.
        let Some(scope) = outermost_body(f, n) else { return };
        if tree.descendants(scope).any(|d| tree.k(d) == K::NameRef && RELEASING.contains(&name_b(f.text(d)))) {
            return;
        }
        let (local, discarded) = match local_of(f, e) {
            Some(p) => (Some(p), None),
            None => match discarded_chain(f, e) {
                Some(chain) => (None, Some(chain)),
                None => return,
            },
        };
        let Some(class) = acquired_class(cx, n) else { return };
        let simple = class.rsplit('.').next().unwrap_or(class);
        let release = if class == HANDLER_THREAD { "quitSafely" } else { "release" };
        if let Some(prop) = local {
            let Some(uses) = plain_uses(cx, prop, scope, class) else { return };
            if class == HANDLER_THREAD && !uses.iter().any(|&(_, sel)| callee_name(f, sel).map(name_b) == Some(b"start")) {
                return;
            }
            if !no_escape(cx, scope, e) {
                return;
            }
            let Some(name) = f.name_node(prop) else { return };
            let x = String::from_utf8_lossy(f.text(name));
            out.report(
                &META,
                prop,
                f.span(name).0,
                format!("{simple} `{x}` is never released: call `{release}()` when done (for example in `finally`), or hand it to an owner that does"),
            );
            if class != HANDLER_THREAD {
                for edit in try_finally(f, prop, &uses, &x, release) {
                    out.fix(edit);
                }
            }
        } else if let Some(chain) = discarded {
            // Each call of the chain is one of the object's members.
            let mut started = false;
            for &sel in &chain {
                let name = callee_name(f, sel).map(name_b);
                if name.is_none_or(installs_listener) {
                    return;
                }
                if class == HANDLER_THREAD && matches!(name, Some(b"getLooper" | b"getThreadHandler")) {
                    return;
                }
                started |= name == Some(b"start");
                if !member_call(cx, sel) {
                    return;
                }
            }
            if class == HANDLER_THREAD && !started {
                return;
            }
            let at = tree.first_child(n).unwrap_or(n);
            out.report(&META, n, f.span(at).0, format!("This {simple} is discarded without `{release}()`; it keeps its native resource (or thread) until garbage collection"));
        }
    }
}

/// The outermost function, accessor, initializer or constructor body around `n` (lambdas and
/// local functions inside it are part of it). `None` outside one.
fn outermost_body(f: &KtFile, n: u32) -> Option<u32> {
    let tree = f.tree;
    let mut found = None;
    let mut cur = n;
    while let Some(p) = tree.parent_of(cur) {
        if matches!(tree.k(p), K::Fun | K::PropertyAccessor | K::ClassInitializer | K::SecondaryConstructor) {
            found = Some(p);
        }
        cur = p;
    }
    found
}

/// The local `val` an acquisition initializes as a whole (parentheses aside): not `var`, not
/// delegated, not a member or top-level property.
fn local_of(f: &KtFile, e: u32) -> Option<u32> {
    let tree = f.tree;
    let mut cur = e;
    let mut p = tree.parent_of(cur)?;
    while tree.k(p) == K::Parenthesized {
        cur = p;
        p = tree.parent_of(cur)?;
    }
    if tree.k(p) != K::Property || tree.parent_of(p).is_none_or(|b| tree.k(b) != K::Block) {
        return None;
    }
    if f.own_token(p, T::Val).is_none() || tree.child(p, K::PropertyDelegate).is_some() || initializer(f, p) != Some(cur) {
        return None;
    }
    Some(p)
}

/// The calls a discarded statement makes on what the acquisition made (`HandlerThread("x")
/// .start()`: `[start()]`): the acquisition is the receiver of a chain of calls without lambda,
/// object or reference arguments, the whole a statement of a block that is not the block's last.
fn discarded_chain(f: &KtFile, e: u32) -> Option<Vec<u32>> {
    let tree = f.tree;
    let mut chain = Vec::new();
    let mut cur = e;
    loop {
        let p = tree.parent_of(cur)?;
        match tree.k(p) {
            K::DotQualified if tree.first_child(p) == Some(cur) => {
                let sel = tree.last_child(p).filter(|&s| tree.k(s) == K::Call && !hands_out(f, s))?;
                chain.push(sel);
                cur = p;
            }
            K::Block => {
                // The last statement of a block may be its value (a lambda's, an `if`'s).
                let last = tree.last_child(p)?;
                let body_of_fun = tree.parent_of(p).is_some_and(|q| matches!(tree.k(q), K::Fun | K::PropertyAccessor | K::ClassInitializer | K::SecondaryConstructor));
                if last == cur && !body_of_fun {
                    return None;
                }
                return Some(chain);
            }
            _ => return None,
        }
    }
}

/// Whether a call passes a lambda, an anonymous function, an object or a callable reference
/// (a listener that could release the object, or keep it).
fn hands_out(f: &KtFile, call: u32) -> bool {
    let tree = f.tree;
    if tree.child(call, K::LambdaArgument).is_some() {
        return true;
    }
    value_args(f, call).any(|a| {
        tree.last_child(a).map(|e| dataflow::skip_parens_down(f, e)).is_some_and(|e| matches!(tree.k(e), K::Lambda | K::Fun | K::ObjectLiteral | K::CallableRef | K::Labeled | K::Annotated))
    })
}

/// The class an acquisition call makes, when every declaration it can mean is one of the table's.
fn acquired_class(cx: &mut Typed, call: u32) -> Option<&'static str> {
    ask::callees(cx, call, |_, c| {
        let s = &c.sig;
        let owner = &*s.owner;
        Some(match s.kind {
            SigKind::Ctor => BY_CONSTRUCTOR.iter().copied().find(|&k| k == owner),
            SigKind::Fun if s.member => {
                let by_factory = BY_FACTORY.iter().find(|&&(k, m)| k == owner && m == &*s.name).map(|&(k, _)| k);
                let by_builder = || BY_BUILDER.iter().find(|&&(b, _)| b == owner && &*s.name == "build").map(|&(_, k)| k);
                by_factory.or_else(by_builder)
            }
            _ => None,
        })
    })
    .flatten()
}

/// Whether a member call installs a listener or a callback on the object
/// (`setOnCompletionListener(l)`, `setCallback(cb)`, `addOnRoutingChangedListener`,
/// `registerAudioDeviceCallback`): the listener gets the object and may release it, whatever the
/// argument is (a named variable, a reference).
fn installs_listener(name: &[u8]) -> bool {
    let has = |w: &[u8]| name.windows(w.len()).any(|x| x == w);
    has(b"Listener") || has(b"Callback") || name.starts_with(b"register") || name.starts_with(b"setOn")
}

/// Whether a call resolves, and every declaration it can mean is a member (not an extension:
/// `let`, `also`, `apply` hand the object on).
fn member_call(cx: &mut Typed, call: u32) -> bool {
    ask::callees(cx, call, |_, c| Some(c.sig.member && c.sig.kind == SigKind::Fun && !RELEASING.contains(&c.sig.name.as_bytes()))) == Some(true)
}

/// Every reference to the local in the function, each the receiver of a member call or a
/// property read, in the code of the local's own function (not in a lambda, an object or a
/// local function), as `(reference, selector)`. `None` on any other use, and on a reference not
/// known.
fn plain_uses(cx: &mut Typed, prop: u32, scope: u32, class: &str) -> Option<Vec<(u32, u32)>> {
    let f = cx.f;
    let tree = f.tree;
    let name = name_b(f.text(f.name_node(prop)?));
    let block = tree.parent_of(prop)?;
    let mut uses = Vec::new();
    for r in tree.descendants(scope) {
        if tree.k(r) != K::NameRef || name_b(f.text(r)) != name || r < prop {
            continue;
        }
        match dataflow::resolve_ref(cx, r) {
            ResolvedRef::Local(VarId::Node(p)) if p == prop => {}
            ResolvedRef::Unknown => return None,
            _ => continue,
        }
        // In the local's own code: no lambda, object or function between it and the block.
        let mut cur = r;
        while let Some(p) = tree.parent_of(cur) {
            if p == block {
                break;
            }
            if matches!(tree.k(p), K::Lambda | K::Fun | K::ObjectLiteral | K::Class | K::ObjectDeclaration) {
                return None;
            }
            cur = p;
        }
        let q = tree.parent_of(r).filter(|&q| matches!(tree.k(q), K::DotQualified | K::SafeQualified) && tree.first_child(q) == Some(r))?;
        let sel = tree.last_child(q).filter(|&s| s != r)?;
        match tree.k(sel) {
            K::Call => {
                let callee = name_b(callee_name(f, sel)?);
                if RELEASING.contains(&callee) || installs_listener(callee) || hands_out(f, sel) || !member_call(cx, sel) {
                    return None;
                }
                if class == HANDLER_THREAD && matches!(callee, b"getLooper" | b"getThreadHandler") {
                    return None;
                }
            }
            K::NameRef => {
                if class == HANDLER_THREAD && matches!(name_b(f.text(sel)), b"looper" | b"threadHandler") {
                    return None;
                }
                // A Java getter (`codec.name`) or a member property; an extension property
                // could keep the object.
                let getter = cx.getter(sel).is_some_and(|c| c.sig.member);
                if !getter && !assigned_setter(cx, q) {
                    return None;
                }
            }
            _ => return None,
        }
        uses.push((r, sel));
    }
    Some(uses)
}

/// Whether `x.prop` is the target of an assignment to a Java setter of the object's class
/// (`player.isLooping = true`).
fn assigned_setter(cx: &mut Typed, q: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    let Some(b) = tree.parent_of(q).filter(|&b| tree.k(b) == K::Binary && tree.first_child(b) == Some(q)) else { return false };
    if !crate::sem::solve::is_assignment(f.op_kind(b)) {
        return false;
    }
    // The property's type is known on the object (a member of the class or its supertypes).
    ask::type_of(cx, q).is_some()
}

/// lint's data-flow analysis (as `Recycle` runs it) from the acquisition through the function:
/// no escape (field, argument, return, array), nothing it could not follow.
fn no_escape(cx: &mut Typed, scope: u32, e: u32) -> bool {
    let mut tracker = EscapeTracker::default();
    let state = dataflow::analyze(cx, scope, &[e], &mut tracker);
    !tracker.escaped && !state.uncertain && !state.failed_resolve
}

/// The suggested fix: the statements after the declaration through the last one using the
/// local, in `try { … } finally { x.release() }`. Only when every use is in a statement of the
/// declaration's own block, the statements start their own lines, and there is one to wrap.
fn try_finally(f: &KtFile, prop: u32, uses: &[(u32, u32)], x: &str, release: &str) -> Vec<Edit> {
    let tree = f.tree;
    let Some(block) = tree.parent_of(prop) else { return Vec::new() };
    let stmts: Vec<u32> = tree.children(block).collect();
    let Some(decl) = stmts.iter().position(|&s| s == prop) else { return Vec::new() };
    let mut last = None;
    for &(r, _) in uses {
        let Some(i) = stmts.iter().position(|&s| tree.descendants(s).contains(&r)) else { return Vec::new() };
        // A use inside a nested block (an `if` branch) leaves the fix out.
        if tree.ancestor(r, &[K::Block]) != Some(block) {
            return Vec::new();
        }
        last = last.max(Some(i));
    }
    let Some(last) = last.filter(|&l| l > decl) else { return Vec::new() };
    // A declaration the `try` would enclose that is used after it: the edit would not compile.
    let mut declared: Vec<&[u8]> = Vec::new();
    for &st in &stmts[decl + 1..=last] {
        match tree.k(st) {
            K::Property | K::Fun | K::Class | K::ObjectDeclaration => declared.extend(f.name_node(st).map(|n| name_b(f.text(n)))),
            K::DestructuringDeclaration => {
                declared.extend(tree.children(st).filter(|&c| tree.k(c) == K::DestructuringEntry).filter_map(|c| f.name_node(c)).map(|n| name_b(f.text(n))));
            }
            _ => {}
        }
    }
    let after = stmts[last + 1..].iter().flat_map(|&st| std::iter::once(st).chain(tree.descendants(st)));
    if after.into_iter().any(|d| tree.k(d) == K::NameRef && declared.contains(&name_b(f.text(d)))) {
        return Vec::new();
    }
    let (first_start, _) = f.span(stmts[decl + 1]);
    let (_, last_end) = f.span(stmts[last]);
    let line_start = f.src[..first_start as usize].iter().rposition(|&b| b == b'\n').map_or(0, |p| p + 1);
    let indent = &f.src[line_start..first_start as usize];
    if line_start == 0 || !indent.iter().all(|&b| b == b' ' || b == b'\t') {
        return Vec::new();
    }
    let indent = String::from_utf8_lossy(indent);
    vec![
        Edit { start: first_start, end: first_start, text: format!("try {{\n{indent}") },
        Edit { start: last_end, end: last_end, text: format!("\n{indent}}} finally {{\n{indent}    {x}.{release}()\n{indent}}}") },
    ]
}
