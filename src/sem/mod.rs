//! Name and type resolution without the compiler (the spike of issue #13).
//!
//! Every question has three answers: yes, no, and unknown. Unknown is what a missing library, an
//! unresolvable supertype, a lambda whose receiver cannot be told or an inference this code does
//! not do comes out as, and a rule that gets it says nothing. Nothing here guesses.
//!
//! `World` (see `stub`) is every declaration of the project and the libraries. `Sem` answers
//! questions about one parsed file against it: what a name refers to, what type an expression
//! has, which functions a call may mean, what parameters a lambda is given.

pub mod flow;
pub mod fx;
pub mod infer;
pub mod solve;
pub mod stub;
pub mod ty;

use crate::classpath as cp;
use crate::kotlin::{KtFile, K, T};
use crate::rules::android::{BUILTIN_CLASSIFIERS, DEFAULT_IMPORTS};
use fx::FxMap;
use std::borrow::Cow;
use std::rc::Rc;
use std::sync::{Arc, RwLock};
use stub::{flag, Decl, DeclId, DeclKind, FileStub, Hint, World, NONE};
use ty::{cls, parse_type, subst, Env, Null, TExpr, Ty, TyArg, Variance};

/// Why an answer is unknown: counted, so a run can say what to build next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Why {
    /// No classpath was given, or a library the code names is not on it.
    Library,
    /// A lambda between the name and its declaration whose receiver cannot be told.
    Lambda,
    /// An explicit receiver whose type is unknown.
    Receiver,
    /// A supertype that cannot be resolved, so inherited members are unknown.
    Supertype,
    /// An import that names nothing known.
    Import,
    /// Candidates that disagree, or none that fit.
    Overload,
    /// A construct this code does not read.
    Unsupported,
    /// Nothing by that name anywhere (generated code, most often).
    Unresolved,
}

pub const WHYS: usize = 8;

#[derive(Default, Clone, Copy)]
pub struct SemStats {
    pub unknown: [u64; WHYS],
    pub lambdas: u64,
    pub lambdas_known: u64,
    pub types: u64,
    pub types_known: u64,
    pub calls: u64,
    pub calls_known: u64,
}

impl SemStats {
    pub fn add(&mut self, o: &SemStats) {
        for i in 0..WHYS {
            self.unknown[i] += o.unknown[i];
        }
        self.lambdas += o.lambdas;
        self.lambdas_known += o.lambdas_known;
        self.types += o.types;
        self.types_known += o.types_known;
        self.calls += o.calls;
        self.calls_known += o.calls_known;
    }
}

/// A class, wherever it is declared.
#[derive(Clone)]
pub enum Cls {
    Proj(DeclId),
    Lib(Arc<cp::Class>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SigKind {
    Fun,
    Prop,
    Ctor,
}

#[derive(Clone, Debug)]
pub struct SParam {
    pub name: Box<str>,
    pub ty: Ty,
    pub has_default: bool,
    pub vararg: bool,
    /// `classpath::param_flags` bits.
    pub flags: u8,
}

/// A function, property or constructor with its types resolved.
#[derive(Clone, Debug)]
pub struct Sig {
    pub name: Box<str>,
    pub kind: SigKind,
    /// The class it is a member of, or the package of a top-level declaration.
    pub owner: Box<str>,
    pub member: bool,
    pub recv: Option<Ty>,
    pub params: Vec<SParam>,
    pub ret: Ty,
    pub tparams: Vec<Box<str>>,
    /// The upper bounds of `tparams`: (parameter, bound). To inference those matter that name
    /// another of them, and the others where only an expected type says what the parameter is.
    pub bounds: Vec<(Box<str>, Ty)>,
    /// `stub::flag` bits.
    pub flags: u32,
    pub decl: Option<DeclId>,
}

/// A member found on a type, with the type's arguments for the owner's parameters.
#[derive(Clone, Debug)]
pub struct Mem {
    pub sig: Arc<Sig>,
    pub env: Env,
}

/// A class and all its supertypes, each written in the class's own type parameters.
pub struct Lin {
    pub items: Vec<Ty>,
    /// Whether every supertype was found. If not, a member that is not found may still exist.
    pub complete: bool,
    /// `kotlin.Any` is not among the libraries: its three members are not known, the rest is.
    pub any_missing: bool,
}

/// Where a type's names are looked up: a file's imports, the classes around, the type
/// parameters in scope.
pub struct Ctx<'c> {
    pub fs: &'c FileStub,
    pub classes: Vec<Box<str>>,
    pub tparams: Vec<Box<str>>,
}

/// What a type reference names, before a typealias is expanded (`Sem::written_classifier`).
#[derive(Clone, Debug, PartialEq)]
pub enum Written {
    Class(String),
    ProjAlias(DeclId),
    LibAlias(String),
}

enum TypeRes {
    Param,
    Class(String),
    AliasProj(DeclId),
    AliasLib(Arc<cp::TypeAlias>),
    Unknown,
}

/// What a file's imports and package offer under one name, by priority: explicit imports, the
/// file's package, star imports, default imports.
#[derive(Default)]
pub struct Scopes {
    pub levels: [Arc<Vec<Arc<Sig>>>; 4],
    pub classes: [Option<Box<str>>; 4],
    /// Every callable across `levels` with an extension receiver, collected once.
    pub exts: Arc<Vec<Arc<Sig>>>,
    /// An explicit import of this name that names nothing known.
    pub unknown_explicit: bool,
    /// A star import of something unknown: it may declare this name.
    pub unknown_star: bool,
}

/// What one package offers under one name.
pub struct PkgHit {
    /// The project's top-level functions and properties (private ones of other files included).
    proj: Vec<DeclId>,
    /// The libraries', private ones left out.
    lib: Arc<Vec<Arc<Sig>>>,
    /// The class, object or typealias of that name, qualified.
    class: Option<Box<str>>,
}

/// What the default imports offer under one name, in a project that declares nothing in their
/// packages.
pub struct DefaultHit {
    sigs: Arc<Vec<Arc<Sig>>>,
    class: Option<Box<str>>,
}

const SHARED_SHARDS: usize = 16;

#[inline]
fn shard_str(s: &str) -> usize {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in s.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    ((h >> 32) as usize) & (SHARED_SHARDS - 1)
}

#[inline]
fn shard_decl(id: DeclId) -> usize {
    let x = ((id.0 as u64) << 32) | (id.1 as u64);
    ((x.wrapping_mul(0x9e3779b97f4a7c15) >> 52) as usize) & (SHARED_SHARDS - 1)
}

/// Sharded L2 caches shared across all Pass-2 worker threads via `World`.
#[derive(Default)]
pub(super) struct SemShared {
    lins: [RwLock<FxMap<Box<str>, Arc<Lin>>>; SHARED_SHARDS],
    lib_tops: [RwLock<FxMap<Box<str>, FxMap<Box<str>, Arc<Vec<Arc<Sig>>>>>>; SHARED_SHARDS],
    lib_members: [RwLock<FxMap<Box<str>, FxMap<Box<str>, Arc<Vec<Arc<Sig>>>>>>; SHARED_SHARDS],
    proj_members: [RwLock<FxMap<DeclId, FxMap<Box<str>, Arc<Vec<Arc<Sig>>>>>>; SHARED_SHARDS],
    members: [RwLock<FxMap<Box<str>, FxMap<Box<str>, Arc<(Vec<Mem>, bool)>>>>; SHARED_SHARDS],
    defaults: [RwLock<FxMap<Box<str>, Arc<DefaultHit>>>; SHARED_SHARDS],
}

/// A file's tables (`Sem`'s), emptied, for the next file to fill without growing them again.
#[derive(Default)]
struct Spare {
    types: FxMap<u32, Ty>,
    type_refs: FxMap<u32, Ty>,
    vals: FxMap<u32, (infer::Val, Option<(u32, bool)>)>,
    quals: FxMap<u32, infer::Qual>,
    getters: FxMap<(u32, u32), Result<Option<infer::Cand>, Why>>,
    call_kinds: FxMap<u32, flow::CallKind>,
    flow_types: FxMap<u32, flow::FlowTy>,
    lams: FxMap<u32, Rc<infer::LamSig>>,
    recvs: FxMap<u32, Recv>,
    envs: FxMap<(u32, usize, bool), (Arc<Sig>, Rc<Env>)>,
    lres: FxMap<u32, solve::Value>,
    cands: FxMap<u32, Result<Rc<Vec<infer::Cand>>, Why>>,
    fitting: FxMap<u32, Rc<Vec<infer::Cand>>>,
    flows: Vec<flow::Tab>,
    flow_idx: FxMap<u32, usize>,
    name_idx: FxMap<u32, Rc<flow::NameIdx>>,
}

/// What the worker keeps from file to file (thread-local L1 cache backed by `World::shared` L2).
#[derive(Default)]
pub struct Cache {
    /// The last file's tables, emptied (`Sem`'s `Drop`).
    spare: Spare,
    /// Library packages' top-level callables, by package then name.
    lib_tops: FxMap<Box<str>, FxMap<Box<str>, Arc<Vec<Arc<Sig>>>>>,
    /// Library classes' own members, by class then name.
    lib_members: FxMap<Box<str>, FxMap<Box<str>, Arc<Vec<Arc<Sig>>>>>,
    pkgs: FxMap<Box<str>, FxMap<Box<str>, Rc<PkgHit>>>,
    defaults: FxMap<Box<str>, Arc<DefaultHit>>,
    no_default: Option<Arc<DefaultHit>>,
    /// Whether a package is the project's alone: no library declares anything in it.
    own_pkgs: FxMap<Box<str>, bool>,
    /// Whether the project declares something in a default import's package.
    defaults_own: Option<bool>,
    empty: Arc<Vec<Arc<Sig>>>,
    lins: FxMap<Box<str>, Arc<Lin>>,
    /// The members of a class without type arguments, inherited ones included, by class then
    /// name, with whether the list is complete.
    members: FxMap<Box<str>, FxMap<Box<str>, Arc<(Vec<Mem>, bool)>>>,
    /// Project classes' own members, by class then name.
    proj_members: FxMap<DeclId, FxMap<Box<str>, Arc<Vec<Arc<Sig>>>>>,
    lib_classes: FxMap<Box<str>, Option<Arc<cp::Class>>>,
    pub stats: SemStats,
    depth: u32,
    /// Project declarations whose signature is being worked out.
    sig_busy: Vec<DeclId>,
    /// The package-private callables of library classes, as (name, parameter count), by class
    /// (`solve`'s `package_private`); `None` for a class with none.
    pkg_private: FxMap<Box<str>, Option<Arc<Vec<(Box<str>, usize)>>>>,
}

/// An implicit receiver: `this` inside a class, an extension function or a lambda with receiver.
#[derive(Clone, Debug)]
pub struct Recv {
    /// Its type, or `Unknown` for a local or anonymous class (then `node` says what it declares).
    pub ty: Ty,
    /// The class, object, object literal or enum entry in this file whose `this` it is.
    pub node: Option<u32>,
    /// Seen from a class in it that is not `inner`: there is no `this`, only what is static (nested
    /// classes, enum entries, Java's static members).
    pub outer: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Local {
    /// A local variable, a parameter, a loop variable, a destructuring entry: its node.
    Var(u32),
    /// A primary constructor parameter seen from an initializer (the parameter, not the property).
    CtorParam(u32),
    Fun(u32),
    Class(u32),
    /// The implicit `it` of this lambda (a `K::Lambda`).
    It(u32),
    /// `field` in an accessor.
    Field,
}

pub enum Level {
    Locals(Vec<Local>),
    Recv(Recv),
    Unknown(Why),
    File,
}

/// Where a walk outward through the scopes is.
pub struct Cursor {
    /// Where the walk started.
    origin: u32,
    n: u32,
    below: u32,
    stage: u8,
    /// 0 while the local declarations are looked through, all the way out; 1 for the receivers
    /// and the file after them.
    phase: u8,
    /// Whether the walk came out of a nested class that is not `inner`.
    outer: bool,
    /// How many companions of superclasses it has given (stage 3).
    supers: usize,
    /// Whether the place is in the parameters of a secondary constructor, or in what it passes to
    /// another one: the class it is of has no instance yet.
    unbuilt: bool,
    done: bool,
}

pub struct Sem<'a> {
    pub f: &'a KtFile<'a>,
    pub w: &'a World,
    pub fs: &'a FileStub,
    pub c: &'a mut Cache,
    pub(crate) types: FxMap<u32, Ty>,
    pub(crate) type_refs: FxMap<u32, Ty>,
    pub(crate) vals: FxMap<u32, (infer::Val, Option<(u32, bool)>)>,
    pub(crate) quals: FxMap<u32, infer::Qual>,
    pub(crate) getters: FxMap<(u32, u32), Result<Option<infer::Cand>, Why>>,
    pub(crate) call_kinds: FxMap<u32, flow::CallKind>,
    pub(crate) flow_types: FxMap<u32, flow::FlowTy>,
    pub(crate) lams: FxMap<u32, Rc<infer::LamSig>>,
    pub(crate) busy: Vec<u32>,
    /// The bodies of functions whose result `flow::call_null` is typing, innermost last.
    pub(crate) bodies: Vec<u32>,
    /// The lowest index into `busy` whose unfinished answer was taken as unknown (a cycle):
    /// what is worked out while that entry is open is not kept, as it may be known once it is.
    pub(crate) cut: usize,
    scopes: FxMap<Box<[u8]>, Rc<Scopes>>,
    /// The implicit receiver each class-like node of the file gives its body.
    recvs: FxMap<u32, Recv>,
    node_decl: Option<FxMap<u32, u32>>,
    /// Names of extension functions and properties declared inside functions or classes of this
    /// file: they can be meant wherever they are in scope, which is not worked out.
    inner_exts: Option<Vec<Box<[u8]>>>,
    /// The line whose expressions are explained on standard error (`GREENLIGHT_TRACE`).
    pub(crate) trace: Option<(u32, u32)>,
    /// What `solve::infer_env` found, by call, candidate and whether lambdas counted.
    pub(crate) envs: FxMap<(u32, usize, bool), (Arc<Sig>, Rc<Env>)>,
    /// What each lambda gives as its result.
    pub(crate) lres: FxMap<u32, solve::Value>,
    /// The names the file checks with `is` or casts (`solve::smart_cast_names`).
    pub(crate) casts: Option<Rc<FxMap<Box<[u8]>, Vec<(u32, u32)>>>>,
    /// The file's local classifiers (in a block) and its local and anonymous classes.
    locals: Option<Rc<(Vec<u32>, Vec<u32>)>>,
    /// `call_cands`' answers, by call.
    cands: FxMap<u32, Result<Rc<Vec<infer::Cand>>, Why>>,
    /// The candidates that fit a call, where `call_cands_gated` did not narrow them.
    pub(crate) prefit: FxMap<u32, Vec<infer::Cand>>,
    /// The candidates of each call before `solve::narrow` chose among them, where it did.
    pub(crate) fitting: FxMap<u32, Rc<Vec<infer::Cand>>>,
    /// What flow typing found (`flow`), a table per body analysed, and which table a body has.
    pub(crate) flows: Vec<flow::Tab>,
    pub(crate) flow_idx: FxMap<u32, usize>,
    pub(crate) flow_depth: u32,
    /// Counts the answers given as unknown only because a body's flow was still being worked
    /// out: what is computed while it changes is not kept.
    pub(crate) vague: u32,
    /// The receiver `resolve_value` last found a member on: the node that gives it, and whether
    /// it is that class's companion.
    pub(crate) last_owner: Option<(u32, bool)>,
    /// `super_companions` by class node.
    super_comps: FxMap<u32, Rc<Vec<Ty>>>,
    /// `flow::NameIdx` of each body asked about, by its root.
    pub(crate) name_idx: FxMap<u32, Rc<flow::NameIdx>>,
    /// Whether the file parsed without errors, once asked (`flow::Sem::flow_ok`).
    pub(crate) parsed_clean: Option<bool>,
    /// `type_of_ref_builtins` is resolving: Kotlin's built-in classes exist with no classpath.
    builtins: bool,
    /// `with_unresolved_supers_ignored` is active: unresolved supertypes do not block resolving
    /// classifiers, values, or unqualified calls when no visible member or classifier shadows them.
    pub(crate) ignore_unresolved_supers: bool,
    /// What `member_ext_conflict` keeps of this file, from its first call on.
    pub(crate) mec: Option<Box<solve::MecFile<'a>>>,
}

/// The classes `type_of_ref_builtins` takes as existing with no classpath: Kotlin's built-in
/// classes of the default-imported package `kotlin`, and the same JDK classes written in full.
const ASSUMED_BUILTINS: &[&str] = &[
    "kotlin.Any", "kotlin.Nothing", "kotlin.Unit", "kotlin.Boolean", "kotlin.Byte", "kotlin.Short", "kotlin.Int", "kotlin.Long", "kotlin.Float", "kotlin.Double", "kotlin.Char", "kotlin.String", "kotlin.CharSequence", "kotlin.Number", "kotlin.Throwable",
    "java.lang.Boolean", "java.lang.Byte", "java.lang.Short", "java.lang.Integer", "java.lang.Long", "java.lang.Float", "java.lang.Double", "java.lang.Character", "java.lang.String", "java.lang.Object", "java.lang.Number",
];

impl Sem<'_> {
    /// Done with the file: its tables go back to the worker's `Cache`, emptied but with their
    /// room, for the next file's `Sem::new`. (Not a `Drop`: that would make every borrow a `Sem`
    /// holds outlive it.)
    pub fn recycle(mut self) {
        let mut types = std::mem::take(&mut self.types);
        types.clear();
        let mut type_refs = std::mem::take(&mut self.type_refs);
        type_refs.clear();
        let mut vals = std::mem::take(&mut self.vals);
        vals.clear();
        let mut quals = std::mem::take(&mut self.quals);
        quals.clear();
        let mut getters = std::mem::take(&mut self.getters);
        getters.clear();
        let mut call_kinds = std::mem::take(&mut self.call_kinds);
        call_kinds.clear();
        let mut flow_types = std::mem::take(&mut self.flow_types);
        flow_types.clear();
        let mut lams = std::mem::take(&mut self.lams);
        lams.clear();
        let mut recvs = std::mem::take(&mut self.recvs);
        recvs.clear();
        let mut envs = std::mem::take(&mut self.envs);
        envs.clear();
        let mut lres = std::mem::take(&mut self.lres);
        lres.clear();
        let mut cands = std::mem::take(&mut self.cands);
        cands.clear();
        let mut fitting = std::mem::take(&mut self.fitting);
        fitting.clear();
        let mut flows = std::mem::take(&mut self.flows);
        flows.clear();
        let mut flow_idx = std::mem::take(&mut self.flow_idx);
        flow_idx.clear();
        let mut name_idx = std::mem::take(&mut self.name_idx);
        name_idx.clear();
        self.c.spare = Spare { types, type_refs, vals, quals, getters, call_kinds, flow_types, lams, recvs, envs, lres, cands, fitting, flows, flow_idx, name_idx };
    }
}

/// Whether a class-like node is a member of its class that has no `this` of it: a nested class that is
/// not `inner`, an object, an enum entry.
pub(crate) fn is_nested(f: &KtFile, class: u32) -> bool {
    f.tree.parent_of(class).is_some_and(|b| f.tree.k(b) == K::ClassBody)
        && match f.tree.k(class) {
            K::Class => !f.has_modifier(class, crate::kotlin::Soft::Inner),
            K::ObjectDeclaration | K::EnumEntry => true,
            _ => false,
        }
}

/// `GREENLIGHT_TRACE=<end of a file's path>:<line>` or `…:<from>-<to>`: what the resolver finds
/// for the calls, lambdas and expressions that start on those lines (line 0: every line) is
/// printed to standard error.
fn trace_line(path: &str) -> Option<(u32, u32)> {
    static T: std::sync::OnceLock<Option<(String, u32, u32)>> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| {
        let v = std::env::var("GREENLIGHT_TRACE").ok()?;
        let (p, l) = v.rsplit_once(':')?;
        let (a, b) = match l.split_once('-') {
            Some((a, b)) => (a.parse().ok()?, b.parse().ok()?),
            None => {
                let a: u32 = l.parse().ok()?;
                if a == 0 { (0, u32::MAX) } else { (a, a) }
            }
        };
        Some((p.to_string(), a, b))
    });
    match t {
        Some((p, a, b)) if path.ends_with(p.as_str()) => Some((*a, *b)),
        _ => None,
    }
}

/// A name as written, without the backticks around it: for comparing names of the same file.
#[inline]
pub(crate) fn name_b(b: &[u8]) -> &[u8] {
    if b.len() >= 2 && b[0] == b'`' && b[b.len() - 1] == b'`' {
        &b[1..b.len() - 1]
    } else {
        b
    }
}

#[inline]
pub(crate) fn name_str(mut b: &[u8]) -> &str {
    while b.first() == Some(&b'`') {
        b = &b[1..];
    }
    while b.last() == Some(&b'`') {
        b = &b[..b.len() - 1];
    }
    if b.is_ascii() {
        // SAFETY: every byte is < 0x80, so `b` is valid UTF-8.
        unsafe { std::str::from_utf8_unchecked(b) }
    } else {
        std::str::from_utf8(b).unwrap_or("")
    }
}

impl<'a> Sem<'a> {
    pub fn new(f: &'a KtFile<'a>, w: &'a World, fs: &'a FileStub, c: &'a mut Cache) -> Sem<'a> {
        let Spare { types, type_refs, vals, quals, getters, call_kinds, flow_types, lams, recvs, envs, lres, cands, fitting, flows, flow_idx, name_idx } = std::mem::take(&mut c.spare);
        Sem { f, w, fs, c, types, type_refs, vals, quals, getters, call_kinds, flow_types, lams, busy: Vec::new(), bodies: Vec::new(), cut: usize::MAX, scopes: FxMap::default(), recvs, node_decl: None, inner_exts: None, trace: trace_line(f.path), envs, lres, casts: None, locals: None, cands, prefit: FxMap::default(), fitting, flows, flow_idx, flow_depth: 0, vague: 0, last_owner: None, name_idx, super_comps: FxMap::default(), parsed_clean: None, builtins: false, ignore_unresolved_supers: false, mec: None }
    }

    pub fn why(&mut self, w: Why) -> Why {
        self.c.stats.unknown[w as usize] += 1;
        if self.trace.is_some() {
            eprintln!("{:w$}  ? {:?}", "", w, w = self.busy.len() * 2);
        }
        w
    }

    /// Whether the node `n` is on the traced line.
    /// Whether `x` is being worked out (a cycle), noting what the answer then depends on.
    pub(crate) fn cycle(&mut self, x: u32) -> bool {
        if self.busy.len() > 64 {
            self.cut = 0;
            return true;
        }
        match self.busy.iter().position(|&b| b == x) {
            Some(i) => {
                self.cut = self.cut.min(i);
                true
            }
            None => false,
        }
    }

    /// Whether what was just worked out may be kept: it took no entry of `busy` still open as
    /// unknown. Clears the mark once no open entry is concerned.
    pub(crate) fn keep(&mut self) -> bool {
        if self.cut >= self.busy.len() {
            self.cut = usize::MAX;
            true
        } else {
            false
        }
    }

    pub(crate) fn traced(&self, n: u32) -> bool {
        match self.trace {
            Some((a, b)) => (a..=b).contains(&self.f.start_line(n)),
            None => false,
        }
    }

    pub(crate) fn tr(&self, n: u32, what: &str, result: &dyn std::fmt::Display) {
        if self.traced(n) {
            let t = String::from_utf8_lossy(self.f.text(n));
            let t: String = t.chars().take(70).map(|c| if c == '\n' { ' ' } else { c }).collect();
            eprintln!("{:w$}{what} `{t}` => {result}", "", w = self.busy.len() * 2);
        }
    }

    // --- classes --------------------------------------------------------------------------

    fn lib_class(&mut self, fq: &str) -> Option<Arc<cp::Class>> {
        if !self.w.has_cp {
            return None;
        }
        if let Some(mask) = self.w.archive_mask(self.fs.module, self.fs.is_test) {
            let key = format!("{}:{}\u{0}{fq}", self.fs.module, u8::from(self.fs.is_test));
            if let Some(c) = self.c.lib_classes.get(key.as_str()) {
                return c.clone();
            }
            let c = self.w.cp.class_in(fq, Some(mask));
            self.c.lib_classes.insert(key.into(), c.clone());
            return c;
        }
        if let Some(c) = self.c.lib_classes.get(fq) {
            return c.clone();
        }
        let c = self.w.cp.class(fq);
        self.c.lib_classes.insert(fq.into(), c.clone());
        c
    }

    /// The project class, object or typealias `fq` as this file sees it
    /// (`World::classifier_from`).
    pub fn classifier(&self, fq: &str) -> Option<DeclId> {
        self.w.classifier_from(fq, self.w.file_index(self.fs.file))
    }

    /// The key of a class in the worker's caches, which outlive the file: a name the project
    /// declares more than once means the declaration this file sees, so it is keyed with that.
    pub fn class_key<'b>(&self, fq: &'b str) -> Cow<'b, str> {
        if !self.w.is_ambiguous(fq) {
            return Cow::Borrowed(fq);
        }
        match self.classifier(fq) {
            Some((file, decl)) => Cow::Owned(format!("{fq}\u{0}{file}.{decl}")),
            None => Cow::Owned(format!("{fq}\u{0}")),
        }
    }

    pub fn class(&mut self, fq: &str) -> Option<Cls> {
        if let Some(id) = self.classifier(fq) {
            return if self.w.decl(id).kind == DeclKind::TypeAlias { None } else { Some(Cls::Proj(id)) };
        }
        if self.w.is_ambiguous(fq) {
            return None;
        }
        self.lib_class(fq).map(Cls::Lib)
    }

    /// Direct constructors of class `fq`, if the class is known.
    pub fn constructors(&mut self, fq: &str) -> Vec<Arc<Sig>> {
        let Some(c) = self.class(fq) else { return Vec::new() };
        self.own_members(&c, "<init>").iter().filter(|s| s.kind == SigKind::Ctor).cloned().collect()
    }

    /// Type of expression `e`, falling back to its classifier type when `e` names a class/object
    /// (e.g., `Base::f` or `OldClass.Companion`).
    pub fn sem_type_or_companion(&mut self, e: u32) -> Ty {
        let t = self.type_of(e);
        if !matches!(t, Ty::Unknown) {
            return t;
        }
        if self.f.tree.k(e) == K::NameRef {
            if let crate::sem::infer::Val::Classifier(fq) = self.resolve_value(e, self.f.text(e)) {
                return Ty::Class { fq: fq.into_string().into(), args: Vec::new(), null: crate::classpath::Null::NotNull, ext_fn: false, suspend_fn: false, flex_mut: false };
            }
        }
        Ty::Unknown
    }

    fn classifier_exists(&mut self, fq: &str) -> bool {
        self.classifier(fq).is_some() || self.w.is_ambiguous(fq) || self.lib_class(fq).is_some() || (self.w.has_cp && self.w.cp.typealias(fq).is_some())
    }

    pub fn class_tparams(&self, c: &Cls) -> Vec<Box<str>> {
        match c {
            Cls::Proj(id) => self.w.decl(*id).type_params.clone(),
            Cls::Lib(l) => l.type_params.iter().map(|p| p.name.clone()).collect(),
        }
    }

    /// The type of a class seen from inside: its own parameters as its arguments.
    pub fn self_type(&mut self, fq: &str) -> Ty {
        let params = match self.class(fq) {
            Some(c) => self.class_tparams(&c),
            None => Vec::new(),
        };
        Ty::Class {
            fq: fq.into(),
            args: params.into_iter().map(|name| TyArg { variance: Variance::Inv, ty: Ty::Param { name: name.into(), null: Null::NotNull } }).collect(),
            null: Null::NotNull,
            ext_fn: false,
            suspend_fn: false,
            flex_mut: false,
        }
    }

    fn env_of(&mut self, t: &Ty) -> Env {
        let Ty::Class { fq, args, .. } = t else { return Vec::new() };
        if args.is_empty() {
            return Vec::new();
        }
        let Some(c) = self.class(fq) else { return Vec::new() };
        // What a `C<in X>` gives is no `X`.
        let given = |a: &TyArg| if a.variance == Variance::In { Ty::Unknown } else { a.ty.clone() };
        self.class_tparams(&c).into_iter().map(Arc::from).zip(args.iter().map(given)).collect()
    }

    // --- contexts and type text -----------------------------------------------------------

    /// The context a project declaration's types are written in.
    pub fn decl_ctx(&self, id: DeclId, include_self: bool) -> Ctx<'a> {
        let fs = &self.w.files[id.0 as usize];
        let mut classes = Vec::new();
        let mut tparams: Vec<Box<str>> = Vec::new();
        let d = &fs.decls[id.1 as usize];
        tparams.extend(d.type_params.iter().cloned());
        let mut p = if include_self && d.kind.is_classifier() { id.1 } else { d.parent };
        while p != NONE {
            let pd = &fs.decls[p as usize];
            classes.push(pd.fq.clone());
            tparams.extend(pd.type_params.iter().cloned());
            p = pd.parent;
        }
        Ctx { fs, classes, tparams }
    }

    /// Resolves the explicit upper bounds of an enclosing type parameter `name` visible at `at`
    /// (inline `T : Bound` and `where T : Bound`), stopping at the innermost declaration declaring
    /// `name`. Returns `None` if `name` is not found or any bound fails to resolve to a concrete
    /// `Ty::Class`. Unbounded `T` yields `kotlin.Any?`.
    pub fn type_param_bounds(&mut self, at: u32, name: &str) -> Option<Vec<Ty>> {
        let f = self.f;
        let mut p = Some(at);
        while let Some(a) = p {
            if matches!(f.tree.k(a), K::Fun | K::Class | K::Property | K::TypeAlias | K::ObjectDeclaration) {
                if let Some(list) = f.tree.child(a, K::TypeParameterList) {
                    if let Some(tp) = f.tree.children(list).find(|&c| f.tree.k(c) == K::TypeParameter && f.name(c).is_some_and(|nm| name_str(nm) == name)) {
                        let mut bounds = Vec::new();
                        if let Some(tr) = f.tree.child(tp, K::TypeReference) {
                            let bt = self.type_of_ref(tr);
                            if !matches!(bt, Ty::Class { .. }) {
                                return None;
                            }
                            bounds.push(bt);
                        }
                        if let Some(cl) = f.tree.child(a, K::TypeConstraintList) {
                            for tc in f.tree.children(cl) {
                                if f.tree.k(tc) != K::TypeConstraint {
                                    continue;
                                }
                                let matches_tp = f.tree.first_child(tc).is_some_and(|c| f.tree.k(c) == K::NameRef && name_str(f.text(c)) == name);
                                if !matches_tp {
                                    continue;
                                }
                                if let Some(tr) = f.tree.child(tc, K::TypeReference) {
                                    let bt = self.type_of_ref(tr);
                                    if !matches!(bt, Ty::Class { .. }) {
                                        return None;
                                    }
                                    bounds.push(bt);
                                }
                            }
                        }
                        if bounds.is_empty() {
                            bounds.push(ty::with_null(cls("kotlin.Any"), Null::Nullable));
                        }
                        return Some(bounds);
                    }
                }
                // A non-inner nested class does not inherit outer type parameters.
                if matches!(f.tree.k(a), K::Class | K::ObjectDeclaration) && !f.has_modifier(a, crate::kotlin::Soft::Inner) {
                    return None;
                }
            }
            p = f.tree.parent_of(a);
        }
        None
    }

    /// The context of a place in the file being checked.
    pub fn node_ctx(&self, n: u32) -> Ctx<'a> {
        let f = self.f;
        let mut classes = Vec::new();
        let mut tparams: Vec<Box<str>> = Vec::new();
        let mut p = Some(n);
        let mut from = n;
        let mut in_args = false;
        while let Some(a) = p {
            if matches!(f.tree.k(a), K::Fun | K::Class | K::Property | K::TypeAlias | K::ObjectDeclaration) {
                if let Some(list) = f.tree.child(a, K::TypeParameterList) {
                    for tp in f.tree.children(list) {
                        if let Some(nm) = f.name(tp) {
                            tparams.push(name_str(nm).into());
                        }
                    }
                }
                // A class's header (its supertypes, its type parameters' bounds, its
                // annotations) is outside its own scope.
                // A supertype constructor's arguments are inside it.
                let header = a != n && (matches!(f.tree.k(from), K::TypeParameterList | K::TypeConstraintList | K::ModifierList) || (f.tree.k(from) == K::SuperTypeList && !in_args));
                if matches!(f.tree.k(a), K::Class | K::ObjectDeclaration) && !header {
                    if let Some(fq) = self.class_fq_of_node_str(a) {
                        classes.push(fq.into());
                    }
                }
            }
            if matches!(f.tree.k(a), K::ValueArgumentList | K::LambdaArgument) {
                in_args = true;
            }
            from = a;
            p = f.tree.parent_of(a);
        }
        Ctx { fs: self.fs, classes, tparams }
    }

    /// Borrowed qualified name of a non-local, non-anonymous class or object of this file from its
    /// precomputed `FileStub` declaration table (zero allocation, zero UTF-8 re-validation).
    #[inline]
    pub fn class_fq_of_node_str(&self, c: u32) -> Option<&'a str> {
        if !matches!(self.f.tree.k(c), K::Class | K::ObjectDeclaration) {
            return None;
        }
        self.fs
            .decls
            .iter()
            .find(|d| {
                d.node == c
                    && matches!(
                        d.kind,
                        DeclKind::Class
                            | DeclKind::Interface
                            | DeclKind::Object
                            | DeclKind::Companion
                            | DeclKind::EnumClass
                            | DeclKind::AnnotationClass
                    )
            })
            .map(|d| d.fq.as_ref())
    }

    /// The qualified name of a class or object of this file, unless it is local or anonymous.
    pub fn class_fq_of_node(&self, c: u32) -> Option<String> {
        self.class_fq_of_node_str(c).map(str::to_string)
    }

    /// The type a `TypeReference` node of this file names. Unknown where a local class, or a
    /// local or anonymous class's member or supertype, may declare a name it uses.
    pub fn type_of_ref(&mut self, type_ref: u32) -> Ty {
        if let Some(t) = self.type_refs.get(&type_ref) {
            return t.clone();
        }
        let t = if self.local_classifier_may_mean(type_ref) {
            Ty::Unknown
        } else {
            let ctx = self.node_ctx(type_ref);
            let text = self.f.text_str(type_ref);
            self.resolve_text(text, &ctx)
        };
        if self.c.depth == 0 {
            self.type_refs.insert(type_ref, t.clone());
        }
        t
    }

    /// `type_of_ref`, with Kotlin's built-in classes (`ASSUMED_BUILTINS`) taken as existing where
    /// no classpath is given: `Boolean` is `kotlin.Boolean` unless something of the file or the
    /// project (a nested class, an explicit import, the package) gives the name another meaning
    /// first, as the compiler resolves it. A star import does not: the compiler's built-in
    /// classifiers (`BUILTIN_CLASSIFIERS`) rank above star imports (measured with kotlinc 2.4),
    /// and a name that is not one of them is `Unknown` under a star import of a package greenlight
    /// cannot see. The answer is not cached, and nothing the worker keeps from file to file is
    /// worked out under it (`lin`), so no other question sees it (the typed source rules ask it:
    /// `rulesrc::types`).
    pub fn type_of_ref_builtins(&mut self, type_ref: u32) -> Ty {
        if self.w.has_cp {
            return self.type_of_ref(type_ref);
        }
        if self.local_classifier_may_mean(type_ref) {
            return Ty::Unknown;
        }
        let ctx = self.node_ctx(type_ref);
        let text = self.f.text_str(type_ref);
        let was = std::mem::replace(&mut self.builtins, true);
        let t = self.resolve_text(text, &ctx);
        self.builtins = was;
        t
    }

    /// Runs `run` on a fresh temporary `Sem` that allows type, value, and unqualified-call lookup
    /// to continue past an enclosing class's unresolved supertype when no visible member or
    /// classifier in scope shadows the name. Neither file-level caches nor shared `World`/`Cache`
    /// signature or member tables are polluted by lenient results.
    pub(crate) fn with_unresolved_supers_ignored<R>(&mut self, run: impl FnOnce(&mut Sem) -> R) -> R {
        let mut lenient = Sem {
            f: self.f,
            w: self.w,
            fs: self.fs,
            c: self.c,
            types: FxMap::default(),
            type_refs: FxMap::default(),
            vals: FxMap::default(),
            quals: FxMap::default(),
            getters: FxMap::default(),
            call_kinds: FxMap::default(),
            flow_types: FxMap::default(),
            lams: FxMap::default(),
            busy: Vec::new(),
            bodies: Vec::new(),
            cut: usize::MAX,
            scopes: FxMap::default(),
            recvs: FxMap::default(),
            node_decl: self.node_decl.clone(),
            inner_exts: self.inner_exts.clone(),
            trace: self.trace,
            envs: FxMap::default(),
            lres: FxMap::default(),
            casts: self.casts.clone(),
            locals: self.locals.clone(),
            cands: FxMap::default(),
            prefit: FxMap::default(),
            fitting: FxMap::default(),
            flows: Vec::new(),
            flow_idx: FxMap::default(),
            flow_depth: 0,
            vague: 0,
            last_owner: None,
            super_comps: FxMap::default(),
            name_idx: FxMap::default(),
            parsed_clean: self.parsed_clean,
            builtins: false,
            ignore_unresolved_supers: true,
            mec: None,
        };
        run(&mut lenient)
    }

    /// The expanded class FQ of a `TypeReference` node, ignoring type arguments and projections
    /// (so `ArrayList<*>` still yields `java.util.ArrayList`).
    pub fn class_fq_of_ref(&mut self, type_ref: u32) -> Option<String> {
        if let Ty::Class { fq, .. } = self.type_of_ref(type_ref) {
            return Some(fq.to_string());
        }
        if self.local_classifier_may_mean(type_ref) {
            return None;
        }
        let ctx = self.node_ctx(type_ref);
        let TExpr::User { segs, .. } = parse_type(self.f.text_str(type_ref)) else { return None };
        let names: Vec<&str> = segs.iter().map(|s| s.as_str()).collect();
        match self.resolve_classifier(&ctx, &names) {
            TypeRes::Class(fq) => Some(fq),
            TypeRes::AliasLib(a) => ty::fq_of(&a.expansion).map(str::to_string),
            TypeRes::AliasProj(id) => {
                let Hint::Text(text) = &self.w.decl(id).ret else { return None };
                let text = text.clone();
                let actx = self.decl_ctx(id, false);
                ty::fq_of(&self.resolve_text(&text, &actx)).map(str::to_string)
            }
            _ => None,
        }
    }

    /// The classifier a `TypeReference` node's own user type names, as written: a typealias is
    /// not expanded. `None` for a type parameter, a function type, a name that cannot be resolved
    /// or one a local classifier may mean.
    pub fn written_classifier(&mut self, type_ref: u32) -> Option<Written> {
        if self.local_classifier_may_mean(type_ref) {
            return None;
        }
        self.written_classifier_at(type_ref, self.f.text_str(type_ref))
    }

    /// What a type written as `text` at node `at` of this file names, as `written_classifier`
    /// says (local classifiers not looked at).
    pub fn written_classifier_at(&mut self, at: u32, text: &str) -> Option<Written> {
        let TExpr::User { segs, .. } = parse_type(text) else { return None };
        let names: Vec<&str> = segs.iter().map(|s| s.as_str()).collect();
        self.written_names_at(at, &names)
    }

    /// What the (non-empty) qualified name `names` written at node `at` of this file names, as
    /// `written_classifier_at` says.
    pub fn written_names_at(&mut self, at: u32, names: &[&str]) -> Option<Written> {
        let ctx = self.node_ctx(at);
        match self.resolve_classifier(&ctx, names) {
            TypeRes::Class(fq) => Some(Written::Class(fq)),
            TypeRes::AliasProj(id) => Some(Written::ProjAlias(id)),
            TypeRes::AliasLib(a) => Some(Written::LibAlias(a.fq.to_string())),
            TypeRes::Param | TypeRes::Unknown => None,
        }
    }

    /// Whether a name the type reference uses first may mean a classifier the symbol table does
    /// not have: a local class declared before it in a block around, a classifier declared in
    /// a local or anonymous class around, or inherited by one.
    pub(crate) fn local_classifier_may_mean(&mut self, type_ref: u32) -> bool {
        let f = self.f;
        if self.locals.is_none() {
            let mut decls = Vec::new();
            let mut classes = Vec::new();
            for n in 0..f.tree.len() as u32 {
                if !matches!(f.tree.k(n), K::Class | K::ObjectDeclaration | K::TypeAlias) {
                    continue;
                }
                if f.tree.parent_of(n).is_some_and(|p| f.tree.k(p) == K::Block) {
                    decls.push(n);
                }
                if f.tree.k(n) != K::TypeAlias && self.class_fq_of_node(n).is_none() {
                    classes.push(n);
                }
            }
            self.locals = Some(Rc::new((decls, classes)));
        }
        let locals = self.locals.clone().unwrap();
        if locals.0.is_empty() && locals.1.is_empty() {
            return false;
        }
        // The first names of the user types inside: `A` of `A.B<C>`, and `C`.
        let mut firsts: Vec<&[u8]> = Vec::new();
        for n in type_ref..f.tree.end[type_ref as usize] {
            if f.tree.k(n) == K::UserType && f.tree.first_child(n).is_some_and(|c| f.tree.k(c) == K::NameRef) {
                firsts.push(name_b(f.text(f.tree.first_child(n).unwrap())));
            }
        }
        if firsts.is_empty() {
            return false;
        }
        let within = |a: u32| a < type_ref && type_ref < f.tree.end[a as usize];
        // A local classifier of that name declared before, in a block around.
        for &d in &locals.0 {
            if d < type_ref && f.name(d).is_some_and(|nm| firsts.contains(&name_b(nm))) && f.tree.parent_of(d).is_some_and(within) {
                return true;
            }
        }
        if !locals.1.iter().any(|&c| within(c)) {
            return false;
        }
        let mut from = type_ref;
        let mut p = f.tree.parent_of(type_ref);
        while let Some(a) = p {
            match f.tree.k(a) {
                K::Class | K::ObjectDeclaration if matches!(f.tree.k(from), K::ClassBody | K::PrimaryConstructor) && self.class_fq_of_node(a).is_none() => {
                    if let Some(body) = f.tree.child(a, K::ClassBody) {
                        if f.tree.children(body).any(|m| matches!(f.tree.k(m), K::Class | K::ObjectDeclaration | K::TypeAlias) && f.name(m).is_some_and(|nm| firsts.contains(&name_b(nm)))) {
                            return true;
                        }
                    }
                    let (supers, complete) = self.node_supers(a);
                    if !complete {
                        return true;
                    }
                    for s in supers {
                        let Some(sfq) = ty::fq_of(&s).map(str::to_string) else { return true };
                        for nm in &firsts {
                            if !matches!(self.scope_nested(&sfq, name_str(nm)), Ok(None)) {
                                return true;
                            }
                        }
                    }
                }
                K::ObjectLiteral => {}
                _ => {}
            }
            from = a;
            p = f.tree.parent_of(a);
        }
        false
    }

    pub fn resolve_text(&mut self, text: &str, ctx: &Ctx) -> Ty {
        let te = parse_type(text);
        self.resolve_texpr(&te, ctx)
    }

    fn resolve_texpr(&mut self, te: &TExpr, ctx: &Ctx) -> Ty {
        match te {
            TExpr::Unknown => Ty::Unknown,
            TExpr::Fun { recv, params, ret, null, suspend } => {
                let mut args: Vec<Ty> = Vec::new();
                if let Some(r) = recv {
                    args.push(self.resolve_texpr(r, ctx));
                }
                for p in params {
                    args.push(self.resolve_texpr(p, ctx));
                }
                args.push(self.resolve_texpr(ret, ctx));
                let n = args.len() - 1;
                Ty::Class {
                    fq: format!("kotlin.Function{n}").into(),
                    args: args.into_iter().map(|ty| TyArg { variance: Variance::Inv, ty }).collect(),
                    null: if *null { Null::Nullable } else { Null::NotNull },
                    ext_fn: recv.is_some(),
                    suspend_fn: *suspend,
                    flex_mut: false,
                }
            }
            TExpr::User { segs, args, null } => {
                let null = if *null { Null::Nullable } else { Null::NotNull };
                let names: Vec<&str> = segs.iter().map(|s| s.as_str()).collect();
                match self.resolve_classifier(ctx, &names) {
                    TypeRes::Param => Ty::Param { name: segs[0].as_str().into(), null },
                    TypeRes::Class(fq) => {
                        let args = args.iter().map(|(v, a)| TyArg { variance: *v, ty: self.resolve_texpr(a, ctx) }).collect();
                        Ty::Class { fq: fq.into(), args, null, ext_fn: false, suspend_fn: false, flex_mut: false }
                    }
                    TypeRes::AliasProj(id) => {
                        if self.c.depth > 16 {
                            return Ty::Unknown;
                        }
                        let d = self.w.decl(id);
                        let Hint::Text(text) = &d.ret else { return Ty::Unknown };
                        let actx = self.decl_ctx(id, false);
                        self.c.depth += 1;
                        let expanded = self.resolve_text(text, &actx);
                        self.c.depth -= 1;
                        // `typealias Id<T> = T`: detekt's types name the alias itself, not what it
                        // stands for here, so nothing is said of it.
                        if matches!(expanded, Ty::Param { .. }) {
                            return Ty::Unknown;
                        }
                        // A projection of an alias's argument is not carried into the expansion.
                        if args.iter().any(|(v, _)| *v != Variance::Inv) {
                            return Ty::Unknown;
                        }
                        let env: Env = d.type_params.iter().cloned().map(Arc::from).zip(args.iter().map(|(_, a)| self.resolve_texpr(a, ctx))).collect();
                        let t = subst(&expanded, &env);
                        if null == Null::Nullable {
                            ty::with_null(t, Null::Nullable)
                        } else {
                            t
                        }
                    }
                    TypeRes::AliasLib(a) => {
                        if args.len() != a.type_params.len() || args.iter().any(|(v, _)| *v != Variance::Inv) {
                            return Ty::Unknown;
                        }
                        let env: Env = a.type_params.iter().map(|p| Arc::from(&*p.name)).zip(args.iter().map(|(_, x)| self.resolve_texpr(x, ctx))).collect();
                        let t = subst(&a.expansion, &env);
                        if null == Null::Nullable {
                            ty::with_null(t, Null::Nullable)
                        } else {
                            t
                        }
                    }
                    TypeRes::Unknown => Ty::Unknown,
                }
            }
        }
    }

    fn finish_classifier(&mut self, mut fq: String, rest: &[&str]) -> TypeRes {
        for seg in rest {
            match self.nested(&fq, seg) {
                Some(n) => fq = n,
                None => return TypeRes::Unknown,
            }
        }
        if let Some(id) = self.classifier(&fq) {
            return if self.w.decl(id).kind == DeclKind::TypeAlias { TypeRes::AliasProj(id) } else { TypeRes::Class(fq) };
        }
        if self.w.is_ambiguous(&fq) {
            return TypeRes::Unknown;
        }
        if self.lib_class(&fq).is_some() || (self.builtins && ASSUMED_BUILTINS.contains(&fq.as_str())) {
            return TypeRes::Class(fq);
        }
        if self.w.has_cp {
            if let Some(t) = self.w.cp.typealias_decl(&fq) {
                return TypeRes::AliasLib(t);
            }
        }
        TypeRes::Unknown
    }

    /// Whether the class `fq` itself declares a classifier `name`.
    fn declares_nested(&mut self, fq: &str, name: &str) -> bool {
        match self.class(fq) {
            Some(Cls::Proj(id)) => {
                let fsd = &self.w.files[id.0 as usize];
                fsd.decls[id.1 as usize].children.iter().any(|&c| fsd.decls[c as usize].kind.is_classifier() && &*fsd.decls[c as usize].name == name)
            }
            Some(Cls::Lib(l)) => l.nested.iter().any(|n| &**n == name),
            None => false,
        }
    }

    /// `Outer.name`: a classifier the class declares. `None` also where only a supertype
    /// declares one (whether that is reachable so is not worked out).
    fn nested(&mut self, class_fq: &str, name: &str) -> Option<String> {
        if self.declares_nested(class_fq, name) {
            return Some(format!("{class_fq}.{name}"));
        }
        None
    }

    fn companion_of(&mut self, class_fq: &str) -> Option<String> {
        match self.class(class_fq)? {
            Cls::Proj(id) => {
                let fsd = &self.w.files[id.0 as usize];
                fsd.decls[id.1 as usize].children.iter().find(|&&c| fsd.decls[c as usize].kind == DeclKind::Companion).map(|&c| fsd.decls[c as usize].fq.to_string())
            }
            Cls::Lib(l) => l.companion.as_ref().map(|c| format!("{class_fq}.{c}")),
        }
    }

    /// What the simple name `name` means as a classifier inside the body of the class `fq`:
    /// what the class declares, else what its companion object declares or one of its
    /// superclasses declares (not its interfaces, nor its superclasses' companions, nor what is
    /// private in a superclass). `Err` when that cannot be told.
    fn scope_nested(&mut self, class_fq: &str, name: &str) -> Result<Option<String>, ()> {
        if self.declares_nested(class_fq, name) {
            return Ok(Some(format!("{class_fq}.{name}")));
        }
        let mut found: Option<String> = None;
        if let Some(c) = self.companion_of(class_fq) {
            if self.declares_nested(&c, name) {
                found = Some(format!("{c}.{name}"));
            }
        }
        let lin = self.lin(class_fq);
        let mut private = false;
        for item in lin.items.iter().skip(1) {
            let Some(fq) = ty::fq_of(item) else { continue };
            if !self.declares_nested(fq, name) {
                continue;
            }
            if self.is_hidden_class(&format!("{fq}.{name}")) {
                private = true;
                continue;
            }
            let interface = match self.class(fq) {
                Some(Cls::Proj(id)) => self.w.decl(id).kind == DeclKind::Interface,
                // A Java interface's nested class: whether it is in scope is not worked out.
                Some(Cls::Lib(l)) if l.kind == cp::ClassKind::Interface => {
                    if l.origin == cp::Origin::Java {
                        return Err(());
                    }
                    true
                }
                _ => false,
            };
            if interface {
                continue;
            }
            if found.is_some() || private {
                return Err(());
            }
            found = Some(format!("{fq}.{name}"));
            break;
        }
        if found.is_none() && !lin.complete && !self.ignore_unresolved_supers {
            return Err(());
        }
        Ok(found)
    }

    /// Whether a class around the node `n` declares or inherits a classifier `name`, in the sense of
    /// `scope_nested`: such a one is nearer than what the file's imports and package offer. `None`
    /// when that cannot be told.
    pub(crate) fn classifier_around(&mut self, n: u32, name: &str) -> Option<bool> {
        let f = self.f;
        let mut known = true;
        let mut p = f.tree.parent_of(n);
        while let Some(class) = p {
            p = f.tree.parent_of(class);
            if !matches!(f.tree.k(class), K::Class | K::ObjectDeclaration | K::EnumEntry) {
                continue;
            }
            if let Some(fq) = self.class_fq_of_node_str(class) {
                match self.scope_nested(fq, name) {
                    Ok(Some(_)) => return Some(true),
                    Ok(None) => {}
                    Err(()) => known = false,
                }
                continue;
            }
            // A local or anonymous class, or an enum entry's body.
            let nested = |&c: &u32| matches!(f.tree.k(c), K::Class | K::ObjectDeclaration | K::TypeAlias) && f.name(c).is_some_and(|x| name_str(x) == name);
            if f.tree.child(class, K::ClassBody).is_some_and(|b| f.tree.children(b).any(|c| nested(&c))) {
                return Some(true);
            }
            let (supers, complete) = self.node_supers(class);
            known &= complete;
            for s in supers {
                match ty::fq_of(&s).map(|fq| self.scope_nested(fq, name)) {
                    Some(Ok(Some(_))) => return Some(true),
                    Some(Ok(None)) => {}
                    Some(Err(())) | None => known = false,
                }
            }
        }
        known.then_some(false)
    }

    fn resolve_classifier(&mut self, ctx: &Ctx, names: &[&str]) -> TypeRes {
        let first = names[0];
        let rest = &names[1..];
        if rest.is_empty() && ctx.tparams.iter().any(|t| &**t == first) {
            return TypeRes::Param;
        }
        if self.c.depth > 24 {
            return TypeRes::Unknown;
        }
        self.c.depth += 1;
        let r = self.resolve_classifier_inner(ctx, first, rest);
        self.c.depth -= 1;
        r
    }

    fn resolve_classifier_inner(&mut self, ctx: &Ctx, first: &str, rest: &[&str]) -> TypeRes {
        // Classifiers nested in the classes around, their companions, or their superclasses.
        for c in &ctx.classes {
            match self.scope_nested(c, first) {
                Ok(Some(fq)) => return self.finish_classifier(fq, rest),
                Ok(None) => {}
                Err(()) => return TypeRes::Unknown,
            }
        }
        let fs = ctx.fs;
        // An explicit import.
        if let Some(imp) = fs.imports.iter().find(|i| !i.star && &*i.name == first) {
            return self.finish_classifier(imp.path.to_string(), rest);
        }
        // An alias hides the declaration's own name from the scopes below.
        let hidden = |fq: &str| fs.imports.iter().any(|i| i.aliased && &*i.path == fq);
        let in_pkg = |pkg: &str| if pkg.is_empty() { first.to_string() } else { format!("{pkg}.{first}") };
        let same = in_pkg(&fs.package);
        if !hidden(&same) && self.classifier_exists(&same) {
            return self.finish_classifier(same, rest);
        }
        if let Some(&(_, p)) = BUILTIN_CLASSIFIERS.iter().find(|(n, _)| *n == first) {
            return self.finish_classifier(format!("{p}.{first}"), rest);
        }
        let mut found: Vec<String> = Vec::new();
        let mut unknown_star = false;
        for imp in fs.imports.iter().filter(|i| i.star) {
            let fq = format!("{}.{first}", imp.path);
            if !hidden(&fq) && self.classifier_exists(&fq) {
                if !found.contains(&fq) {
                    found.push(fq);
                }
            } else if !self.w.has_package(&imp.path) && !self.classifier_exists(&imp.path) {
                unknown_star = true;
            }
        }
        match found.len() {
            1 => return self.finish_classifier(found.pop().unwrap(), rest),
            0 if unknown_star => return TypeRes::Unknown,
            0 => {}
            _ => return TypeRes::Unknown,
        }
        for d in DEFAULT_IMPORTS {
            if self.w.has_cp && !self.w.default_import_may_have(first) && !self.w.has_project_package(d) {
                continue;
            }
            let fq = format!("{d}.{first}");
            if !hidden(&fq) && (self.classifier_exists(&fq) || (self.builtins && ASSUMED_BUILTINS.contains(&fq.as_str()))) {
                return self.finish_classifier(fq, rest);
            }
        }
        // A qualified name: the longest package, then classes.
        if !rest.is_empty() && self.builtins {
            let full = std::iter::once(first).chain(rest.iter().copied()).collect::<Vec<_>>().join(".");
            if ASSUMED_BUILTINS.contains(&full.as_str()) {
                return TypeRes::Class(full);
            }
        }
        if !rest.is_empty() {
            let mut pkg = first.to_string();
            let mut i = 0;
            while i < rest.len() {
                let next = format!("{pkg}.{}", rest[i]);
                if self.classifier_exists(&next) {
                    return self.finish_classifier(next, &rest[i + 1..]);
                }
                if !self.w.has_package(&next) && !self.w.has_package(&pkg) {
                    break;
                }
                pkg = next;
                i += 1;
            }
        }
        TypeRes::Unknown
    }

    // --- supertypes -----------------------------------------------------------------------

    /// A class with all its supertypes.
    pub fn lin(&mut self, fq: &str) -> Arc<Lin> {
        let key = self.class_key(fq);
        if let Some(l) = self.c.lins.get(key.as_ref()) {
            return l.clone();
        }
        let shard = &self.w.shared.lins[shard_str(key.as_ref())];
        let hit = shard.read().unwrap_or_else(|e| e.into_inner()).get(key.as_ref()).cloned();
        if let Some(l) = hit {
            self.c.lins.insert(key.into_owned().into_boxed_str(), l.clone());
            return l;
        }
        // The worker's cache outlives the file and the question: never `type_of_ref_builtins`'
        // or `with_unresolved_supers_ignored`'s assumptions in it.
        let was = std::mem::replace(&mut self.builtins, false);
        let was_supers = std::mem::replace(&mut self.ignore_unresolved_supers, false);
        let l = self.lin_inner(fq, key.into_owned().into_boxed_str());
        self.builtins = was;
        self.ignore_unresolved_supers = was_supers;
        l
    }

    fn lin_inner(&mut self, fq: &str, key: Box<str>) -> Arc<Lin> {
        // While this one is being worked out, a cycle through it sees it as incomplete.
        self.c.lins.insert(key.clone(), Arc::new(Lin { items: vec![cls(fq)], complete: false, any_missing: false }));
        let me = self.self_type(fq);
        let mut items: Vec<Ty> = vec![me];
        let mut complete = true;
        let mut used_ambig = self.w.is_ambiguous(fq);
        let mut i = 0;
        while i < items.len() {
            let t = items[i].clone();
            i += 1;
            let Ty::Class { fq: tfq, .. } = &t else { continue };
            if self.w.is_ambiguous(tfq) {
                used_ambig = true;
            }
            let Some(c) = self.class(tfq) else {
                complete = false;
                continue;
            };
            let env = self.env_of(&t);
            let supers: Vec<Ty> = match &c {
                Cls::Proj(id) => {
                    let d = self.w.decl(*id);
                    let ctx = self.decl_ctx(*id, false);
                    let mut v: Vec<Ty> = d.supers.iter().map(|s| self.resolve_text(s, &ctx)).collect();
                    match d.kind {
                        DeclKind::EnumClass => v.push(ty::cls_args("kotlin.Enum", vec![t.clone()])),
                        DeclKind::AnnotationClass => v.push(cls("kotlin.Annotation")),
                        _ => {}
                    }
                    v
                }
                Cls::Lib(l) => l.supertypes.clone(),
            };
            for s in supers {
                let s = subst(&s, &env);
                match &s {
                    Ty::Class { fq: sfq, .. } => {
                        if !items.iter().any(|x| ty::fq_of(x) == Some(&**sfq)) {
                            items.push(ty::with_null(s, Null::NotNull));
                        }
                    }
                    _ => complete = false,
                }
            }
        }
        if !items.iter().any(|x| ty::is_class(x, "kotlin.Any")) {
            items.push(cls("kotlin.Any"));
        }
        let any_missing = self.class("kotlin.Any").is_none();
        let l = Arc::new(Lin { items, complete, any_missing });
        if !used_ambig {
            let shard = &self.w.shared.lins[shard_str(&key)];
            shard.write().unwrap_or_else(|e| e.into_inner()).entry(key.clone()).or_insert_with(|| l.clone());
        }
        self.c.lins.insert(key, l.clone());
        l
    }

    /// `t` seen as an instance of the class `target` (a supertype of its class), with `t`'s
    /// arguments carried through. `Err` when not a subtype; `Ok(None)` when that cannot be told.
    pub fn as_super(&mut self, t: &Ty, target: &str) -> Result<Option<Ty>, ()> {
        let Ty::Class { fq, .. } = t else { return Ok(None) };
        if &**fq == target {
            return Ok(Some(t.clone()));
        }
        let lin = self.lin(fq);
        match lin.items.iter().find(|item| ty::is_class(item, target)) {
            Some(item) => {
                let env = self.env_of(t);
                Ok(Some(subst(item, &env)))
            }
            None if lin.complete => Err(()),
            None => Ok(None),
        }
    }

    // --- signatures -----------------------------------------------------------------------

    /// Whether a type reference text written in `ctx` expands through one or more project
    /// `typealias`es to a `@Composable` function type (with Compose's own
    /// `androidx.compose.runtime.Composable` on the classpath and unshadowed in the alias's file).
    pub fn expands_to_composable_alias(&mut self, text: &str, ctx: &Ctx<'_>) -> bool {
        self.expands_to_composable_alias_depth(text, ctx, 0)
    }

    fn expands_to_composable_alias_depth(&mut self, text: &str, ctx: &Ctx<'_>, depth: u8) -> bool {
        const COMPOSABLE: &str = "androidx.compose.runtime.Composable";
        if depth >= 8 {
            return false;
        }
        let TExpr::User { segs, .. } = parse_type(text) else { return false };
        let names: Vec<&str> = segs.iter().map(|s| s.as_str()).collect();
        let TypeRes::AliasProj(id) = self.resolve_classifier(ctx, &names) else { return false };
        let d = self.w.decl(id);
        let actx = self.decl_ctx(id, false);
        if d.composable_alias {
            if self.class(COMPOSABLE).is_none() {
                return false;
            }
            let t = self.resolve_text("Composable", &actx);
            return !ty::fq_of(&t).is_some_and(|fq| fq != COMPOSABLE);
        }
        let Hint::Text(rhs) = &d.ret else { return false };
        let rhs = rhs.clone();
        self.expands_to_composable_alias_depth(&rhs, &actx, depth + 1)
    }

    pub fn proj_sig(&mut self, id: DeclId) -> Arc<Sig> {
        // Kept for every worker: a declaration's signature does not depend on who asks.
        if !self.ignore_unresolved_supers {
            if let Some(s) = self.w.sig_cell(id).get() {
                return s.clone();
            }
        }
        let fsd = &self.w.files[id.0 as usize];
        let d: &Decl = &fsd.decls[id.1 as usize];
        let ctx = self.decl_ctx(id, false);
        let (owner, member): (Box<str>, bool) = if d.parent == NONE { (fsd.package.clone(), false) } else { (fsd.decls[d.parent as usize].fq.clone(), true) };
        let params = d
            .params
            .iter()
            .map(|p| {
                let mut flags = p.flags;
                if flags & cp::param_flags::COMPOSABLE == 0 && self.expands_to_composable_alias(&p.ty, &ctx) {
                    flags |= cp::param_flags::COMPOSABLE;
                }
                SParam { name: p.name.clone(), ty: self.resolve_text(&p.ty, &ctx), has_default: p.has_default, vararg: p.vararg, flags }
            })
            .collect();
        let recv = d.receiver.as_ref().map(|r| self.resolve_text(r, &ctx));
        let (kind, ret, tparams) = match d.kind {
            DeclKind::Ctor => {
                let me = self.self_type(&owner);
                let class_params = match self.classifier(&owner) {
                    Some(cid) => self.w.decl(cid).type_params.clone(),
                    None => Vec::new(),
                };
                (SigKind::Ctor, me, class_params)
            }
            DeclKind::Prop | _ => {
                // A declaration whose type is that of a call (`fun a() = b()`) asks for other
                // signatures: one that comes back to this one has no answer (and is not kept).
                let again = self.c.sig_busy.contains(&id);
                let ret = if again {
                    Ty::Unknown
                } else {
                    self.c.sig_busy.push(id);
                    let t = self.hint_ty(id, &ctx);
                    self.c.sig_busy.pop();
                    t
                };
                let kind = if d.kind == DeclKind::Prop { SigKind::Prop } else { SigKind::Fun };
                let bounds = self.bounds_of(id, &ctx);
                let sig = Arc::new(Sig { name: d.name.clone(), kind, owner, member, recv, params, ret, tparams: d.type_params.clone(), bounds, flags: d.flags, decl: Some(id) });
                if again || self.ignore_unresolved_supers {
                    return sig;
                }
                return self.w.sig_cell(id).get_or_init(|| sig).clone();
            }
        };
        let parent_fq = if d.parent == NONE { None } else { Some(fsd.decls[d.parent as usize].fq.clone()) };
        let bounds = match parent_fq.and_then(|fq| self.classifier(&fq)) {
            Some(cid) => {
                let cctx = self.decl_ctx(cid, false);
                self.bounds_of(cid, &cctx)
            }
            _ => Vec::new(),
        };
        let sig = Arc::new(Sig { name: d.name.clone(), kind, owner, member, recv, params, ret, tparams, bounds, flags: d.flags, decl: Some(id) });
        if self.ignore_unresolved_supers {
            return sig;
        }
        self.w.sig_cell(id).get_or_init(|| sig).clone()
    }

    /// A project declaration's type parameters' bounds, resolved.
    fn bounds_of(&mut self, id: DeclId, ctx: &Ctx) -> Vec<(Box<str>, Ty)> {
        let d = self.w.decl(id);
        if d.type_param_bounds.is_empty() {
            return Vec::new();
        }
        let raw = d.type_param_bounds.clone();
        raw.into_iter().map(|(n, b)| (n, self.resolve_text(&b, ctx))).collect()
    }

    fn hint_ty(&mut self, id: DeclId, ctx: &Ctx) -> Ty {
        let d = self.w.decl(id);
        match &d.ret {
            Hint::None => Ty::Unknown,
            Hint::Text(t) => self.resolve_text(t, ctx),
            Hint::Unit => cls("kotlin.Unit"),
            Hint::Str => cls("kotlin.String"),
            Hint::Int => cls("kotlin.Int"),
            Hint::Long => cls("kotlin.Long"),
            Hint::Float => cls("kotlin.Float"),
            Hint::Double => cls("kotlin.Double"),
            Hint::Bool => cls("kotlin.Boolean"),
            Hint::Char => cls("kotlin.Char"),
            Hint::CallOf(name) => {
                // A member function of a class around may be what is called: the class's own
                // private ones too, whichever file is being checked.
                for c in &ctx.classes {
                    let t = cls(c);
                    let (mems, complete) = self.members_walk(&t, name, false);
                    // Nor the constructor of a class nested in it, or in a class it extends.
                    if !mems.is_empty() || !complete || self.scope_nested(c, name) != Ok(None) {
                        return Ty::Unknown;
                    }
                    // Its companion object's and those of its superclasses too.
                    for item in &self.lin(c).items {
                        let Some(companion) = ty::fq_of(item).and_then(|fq| self.companion_of(fq)) else { continue };
                        let (mems, complete) = self.members_walk(&cls(&companion), name, false);
                        if !mems.is_empty() || !complete {
                            return Ty::Unknown;
                        }
                    }
                }
                // An initializer sees the constructor's parameters.
                if d.kind == DeclKind::Prop && d.parent != NONE {
                    let decls = &ctx.fs.decls;
                    if decls[d.parent as usize].children.iter().map(|&c| &decls[c as usize]).any(|c| c.kind == DeclKind::Ctor && c.params.iter().any(|p| p.name == *name)) {
                        return Ty::Unknown;
                    }
                }
                let scopes = self.scan_scopes(ctx.fs, name);
                self.top_call_type(&scopes)
            }
        }
    }

    /// The type of `name(…)` where `name` is found at file level: a constructor's class, or what
    /// every function of the first level that has any agrees on.
    fn top_call_type(&mut self, scopes: &Scopes) -> Ty {
        if scopes.unknown_explicit {
            return Ty::Unknown;
        }
        for lvl in 0..4 {
            let funs: Vec<&Arc<Sig>> = scopes.levels[lvl].iter().filter(|s| s.kind == SigKind::Fun && s.recv.is_none()).collect();
            let class = scopes.classes[lvl].clone();
            if lvl >= 2 && scopes.unknown_star && funs.is_empty() && class.is_none() {
                return Ty::Unknown;
            }
            if funs.is_empty() && class.is_none() {
                continue;
            }
            if lvl == 3 && scopes.unknown_star {
                return Ty::Unknown;
            }
            let mut out: Option<Ty> = None;
            let mut put = |t: Ty| -> bool {
                let t = ty::erase_params(&t);
                match &out {
                    None => {
                        out = Some(t);
                        true
                    }
                    Some(o) => *o == t,
                }
            };
            // An `expect` function and its `actual`, all in one module here: the call is ambiguous.
            let twice = |a: &Sig, b: &Sig| a.decl.is_some() && b.decl.is_some() && a.owner == b.owner && a.params.len() == b.params.len() && a.params.iter().zip(&b.params).all(|(x, y)| x.ty == y.ty && x.vararg == y.vararg);
            if funs.iter().enumerate().any(|(i, a)| funs[i + 1..].iter().any(|b| twice(a, b))) {
                return Ty::Unknown;
            }
            for f in funs {
                if !put(f.ret.clone()) {
                    return Ty::Unknown;
                }
            }
            if let Some(c) = class {
                let constructed = match self.class(&c) {
                    Some(Cls::Proj(id)) => matches!(self.w.decl(id).kind, DeclKind::Class | DeclKind::EnumClass | DeclKind::AnnotationClass),
                    Some(Cls::Lib(l)) => matches!(l.kind, cp::ClassKind::Class | cp::ClassKind::AnnotationClass),
                    None => return Ty::Unknown,
                };
                if constructed {
                    if !put(cls(&c)) {
                        return Ty::Unknown;
                    }
                } else if !self.never_called(&c) {
                    // A SAM constructor or an `invoke`: not read.
                    return Ty::Unknown;
                }
            }
            return out.unwrap_or(Ty::Unknown);
        }
        Ty::Unknown
    }

    fn lib_sig(c: &cp::Callable, owner: &str, member: bool) -> Sig {
        use cp::callable_flags as cf;
        let mut flags = 0;
        for (from, to) in [(cf::PRIVATE, flag::PRIVATE), (cf::PROTECTED, flag::PROTECTED), (cf::INTERNAL, flag::INTERNAL), (cf::STATIC, flag::STATIC), (cf::SUSPEND, flag::SUSPEND), (cf::VAR, flag::VAR), (cf::ABSTRACT, flag::ABSTRACT), (cf::OPERATOR, flag::OPERATOR), (cf::CONTRACT, flag::CONTRACT), (cf::INLINE, flag::INLINE), (cf::INLINE_MIXED, flag::INLINE_MIXED), (cf::NULL_EXACT, flag::NULL_EXACT), (cf::DEPRECATED, flag::DEPRECATED), (cf::HIDDEN, flag::HIDDEN)] {
            if c.flags & from != 0 {
                flags |= to;
            }
        }
        Sig {
            name: c.name.clone(),
            kind: match c.kind {
                cp::CallableKind::Fun => SigKind::Fun,
                cp::CallableKind::Ctor => SigKind::Ctor,
                cp::CallableKind::Prop | cp::CallableKind::JavaField => SigKind::Prop,
            },
            owner: owner.into(),
            member,
            recv: c.receiver.clone(),
            params: c.params.iter().enumerate().map(|(i, p)| SParam { name: p.name.clone(), ty: p.ty.clone(), has_default: p.has_default, vararg: p.vararg, flags: c.param_flags.get(i).copied().unwrap_or(0) }).collect(),
            ret: c.ret.clone(),
            tparams: c.type_params.iter().map(|t| t.name.clone()).collect(),
            bounds: c.type_params.iter().flat_map(|t| t.bounds.iter().map(move |b| (t.name.clone(), b.clone()))).collect(),
            flags,
            decl: None,
        }
    }

    /// A library package's top-level functions and properties of one name.
    fn lib_top(&mut self, package: &str, name: &str) -> Arc<Vec<Arc<Sig>>> {
        if let Some(mask) = self.w.archive_mask(self.fs.module, self.fs.is_test) {
            let pkey = format!("{}:{}\u{0}{package}", self.fs.module, u8::from(self.fs.is_test));
            if let Some(v) = self.c.lib_tops.get(pkey.as_str()).and_then(|p| p.get(name)) {
                return v.clone();
            }
            let v: Vec<Arc<Sig>> = if self.w.has_cp {
                self.w.cp.callables_in(package, name, Some(mask)).iter().map(|c| Arc::new(Self::lib_sig(c, package, false))).collect()
            } else {
                Vec::new()
            };
            let v = if v.is_empty() { self.c.empty.clone() } else { Arc::new(v) };
            if !self.c.lib_tops.contains_key(pkey.as_str()) {
                self.c.lib_tops.insert(pkey.clone().into(), FxMap::default());
            }
            self.c.lib_tops.get_mut(pkey.as_str()).unwrap().insert(name.into(), v.clone());
            return v;
        }
        if let Some(v) = self.c.lib_tops.get(package).and_then(|p| p.get(name)) {
            return v.clone();
        }
        let shard = &self.w.shared.lib_tops[shard_str(package)];
        let hit = shard.read().unwrap_or_else(|e| e.into_inner()).get(package).and_then(|p| p.get(name)).cloned();
        let v = if let Some(hit) = hit {
            hit
        } else {
            let v: Vec<Arc<Sig>> = if self.w.has_cp { self.w.cp.callables(package, name).iter().map(|c| Arc::new(Self::lib_sig(c, package, false))).collect() } else { Vec::new() };
            let v = if v.is_empty() { self.c.empty.clone() } else { Arc::new(v) };
            let mut w = shard.write().unwrap_or_else(|e| e.into_inner());
            if !w.contains_key(package) {
                w.insert(package.into(), FxMap::default());
            }
            w.get_mut(package).unwrap().entry(name.into()).or_insert_with(|| v.clone()).clone()
        };
        if !self.c.lib_tops.contains_key(package) {
            self.c.lib_tops.insert(package.into(), FxMap::default());
        }
        self.c.lib_tops.get_mut(package).unwrap().insert(name.into(), v.clone());
        v
    }

    /// What the package `package` offers under `name`.
    fn pkg_hit(&mut self, package: &str, name: &str) -> Rc<PkgHit> {
        if let Some(h) = self.c.pkgs.get(package).and_then(|p| p.get(name)) {
            return h.clone();
        }
        let proj = self.w.top_level(package, name).to_vec();
        // A package of the project that no library has anything in: nothing to ask the libraries.
        let own = match self.c.own_pkgs.get(package) {
            Some(&o) => o,
            None => {
                let o = self.w.has_project_package(package) && !(self.w.has_cp && self.w.cp.has_package(package));
                self.c.own_pkgs.insert(package.into(), o);
                o
            }
        };
        let fq = if package.is_empty() { name.to_string() } else { format!("{package}.{name}") };
        let (lib, exists) = if own {
            (self.c.empty.clone(), self.classifier(&fq).is_some() || self.w.is_ambiguous(&fq))
        } else {
            let all = self.lib_top(package, name);
            let lib = if all.iter().all(|s| s.flags & flag::PRIVATE == 0) { all } else { Arc::new(all.iter().filter(|s| s.flags & flag::PRIVATE == 0).cloned().collect()) };
            (lib, self.classifier_exists(&fq))
        };
        let class = if exists { Some(fq.into_boxed_str()) } else { None };
        let h = Rc::new(PkgHit { proj, lib, class });
        if !self.c.pkgs.contains_key(package) {
            self.c.pkgs.insert(package.into(), FxMap::default());
        }
        self.c.pkgs.get_mut(package).unwrap().insert(name.into(), h.clone());
        h
    }

    /// What the default imports offer under `name`; `None` where the project declares
    /// something in one of their packages (then each package is asked).
    fn default_hit(&mut self, name: &str) -> Option<Arc<DefaultHit>> {
        let own = match self.c.defaults_own {
            Some(o) => o,
            None => {
                let o = DEFAULT_IMPORTS.iter().any(|d| self.w.has_project_package(d));
                self.c.defaults_own = Some(o);
                o
            }
        };
        if own {
            return None;
        }
        if !self.w.default_import_may_have(name) {
            if self.c.no_default.is_none() {
                self.c.no_default = Some(Arc::new(DefaultHit { sigs: self.c.empty.clone(), class: None }));
            }
            return self.c.no_default.clone();
        }
        if let Some(h) = self.c.defaults.get(name) {
            return Some(h.clone());
        }
        let shard = &self.w.shared.defaults[shard_str(name)];
        let hit = shard.read().unwrap_or_else(|e| e.into_inner()).get(name).cloned();
        let h = if let Some(hit) = hit {
            hit
        } else {
            let mut sigs: Vec<Arc<Sig>> = Vec::new();
            let mut class = None;
            for d in DEFAULT_IMPORTS {
                let h = self.pkg_hit(d, name);
                sigs.extend(h.lib.iter().cloned());
                if class.is_none() {
                    class = h.class.clone();
                }
            }
            let sigs = if sigs.is_empty() { self.c.empty.clone() } else { Arc::new(sigs) };
            let h = Arc::new(DefaultHit { sigs, class });
            shard.write().unwrap_or_else(|e| e.into_inner()).entry(name.into()).or_insert_with(|| h.clone()).clone()
        };
        self.c.defaults.insert(name.into(), h.clone());
        Some(h)
    }

    /// A class's own members of one name (not inherited ones), constructors under `<init>`.
    fn own_members(&mut self, c: &Cls, name: &str) -> Arc<Vec<Arc<Sig>>> {
        match c {
            Cls::Proj(id) => {
                if self.ignore_unresolved_supers {
                    let fsd = &self.w.files[id.0 as usize];
                    let kids: Vec<u32> = fsd.decls[id.1 as usize].children.iter().copied().filter(|&k| &*fsd.decls[k as usize].name == name && matches!(fsd.decls[k as usize].kind, DeclKind::Fun | DeclKind::Prop | DeclKind::Ctor)).collect();
                    return if kids.is_empty() { self.c.empty.clone() } else { Arc::new(kids.into_iter().map(|k| self.proj_sig((id.0, k))).collect()) };
                }
                if let Some(v) = self.c.proj_members.get(id).and_then(|m| m.get(name)) {
                    return v.clone();
                }
                let shard = &self.w.shared.proj_members[shard_decl(*id)];
                let hit = shard.read().unwrap_or_else(|e| e.into_inner()).get(id).and_then(|m| m.get(name)).cloned();
                let v = if let Some(hit) = hit {
                    hit
                } else {
                    let fsd = &self.w.files[id.0 as usize];
                    let kids: Vec<u32> = fsd.decls[id.1 as usize].children.iter().copied().filter(|&k| &*fsd.decls[k as usize].name == name && matches!(fsd.decls[k as usize].kind, DeclKind::Fun | DeclKind::Prop | DeclKind::Ctor)).collect();
                    let v: Vec<Arc<Sig>> = kids.into_iter().map(|k| self.proj_sig((id.0, k))).collect();
                    let v = if v.is_empty() { self.c.empty.clone() } else { Arc::new(v) };
                    shard.write().unwrap_or_else(|e| e.into_inner()).entry(*id).or_default().entry(name.into()).or_insert_with(|| v.clone()).clone()
                };
                self.c.proj_members.entry(*id).or_default().insert(name.into(), v.clone());
                v
            }
            Cls::Lib(l) => {
                if let Some(v) = self.c.lib_members.get(&*l.fq).and_then(|m| m.get(name)) {
                    return v.clone();
                }
                let shard = &self.w.shared.lib_members[shard_str(&l.fq)];
                let hit = shard.read().unwrap_or_else(|e| e.into_inner()).get(&*l.fq).and_then(|m| m.get(name)).cloned();
                let v = if let Some(hit) = hit {
                    hit
                } else {
                    let v: Vec<Arc<Sig>> = l
                        .members
                        .iter()
                        .filter(|m| if name == "<init>" { m.kind == cp::CallableKind::Ctor } else { m.kind != cp::CallableKind::Ctor && &*m.name == name })
                        .map(|m| {
                            let mut s = Self::lib_sig(m, &l.fq, true);
                            if s.kind == SigKind::Ctor {
                                s.name = "<init>".into();
                                s.tparams = l.type_params.iter().map(|t| t.name.clone()).collect();
                                s.bounds = l.type_params.iter().flat_map(|t| t.bounds.iter().map(move |b| (t.name.clone(), b.clone()))).collect();
                                s.ret = Ty::Class {
                                    fq: l.fq.clone().into(),
                                    args: l.type_params.iter().map(|t| TyArg { variance: Variance::Inv, ty: Ty::Param { name: t.name.clone().into(), null: Null::NotNull } }).collect(),
                                    null: Null::NotNull,
                                    ext_fn: false,
                                    suspend_fn: false,
                                    flex_mut: false,
                                };
                            }
                            Arc::new(s)
                        })
                        .collect();
                    let v = if v.is_empty() { self.c.empty.clone() } else { Arc::new(v) };
                    let mut w = shard.write().unwrap_or_else(|e| e.into_inner());
                    if !w.contains_key(&*l.fq) {
                        w.insert(l.fq.clone(), FxMap::default());
                    }
                    w.get_mut(&*l.fq).unwrap().entry(name.into()).or_insert_with(|| v.clone()).clone()
                };
                if !self.c.lib_members.contains_key(&*l.fq) {
                    self.c.lib_members.insert(l.fq.clone(), FxMap::default());
                }
                self.c.lib_members.get_mut(&*l.fq).unwrap().insert(name.into(), v.clone());
                v
            }
        }
    }

    /// Whether a private member is visible from the file being checked: only a class of this
    /// file can show its private members here.
    fn visible(&self, s: &Sig) -> bool {
        if s.flags & flag::PRIVATE == 0 {
            return true;
        }
        match s.decl {
            Some(id) => self.w.files[id.0 as usize].file == self.fs.file,
            None => false,
        }
    }

    /// The members of a type by name, inherited ones included, and whether the list is complete.
    pub fn members(&mut self, t: &Ty, name: &str) -> (Vec<Mem>, bool) {
        if self.ignore_unresolved_supers {
            return self.members_walk(t, name, true);
        }
        let Ty::Class { fq, args, .. } = t else { return (Vec::new(), false) };
        // The member table of `fq` (expressed in `fq`'s own type parameters) is kept from file
        // to file; when `t` supplies type arguments, substitute them into each matching member's
        // env instead of re-walking the supertype linearization.
        let key = self.class_key(fq);
        let all = match self.c.members.get(key.as_ref()).and_then(|m| m.get(name)) {
            Some(m) => m.clone(),
            None => {
                let shareable = !self.builtins && !self.w.is_ambiguous(fq);
                let shard = &self.w.shared.members[shard_str(key.as_ref())];
                let m = if shareable {
                    shard.read().unwrap_or_else(|e| e.into_inner()).get(key.as_ref()).and_then(|m| m.get(name)).cloned()
                } else {
                    None
                };
                let m = match m {
                    Some(hit) => hit,
                    None => {
                        let computed = Arc::new(self.members_walk(&cls(fq), name, false));
                        if shareable {
                            let lin = self.lin(fq);
                            let any_ambig = lin.items.iter().any(|it| ty::fq_of(it).is_some_and(|sfq| self.w.is_ambiguous(sfq)));
                            if !any_ambig {
                                let mut w = shard.write().unwrap_or_else(|e| e.into_inner());
                                if !w.contains_key(key.as_ref()) {
                                    w.insert(key.as_ref().into(), FxMap::default());
                                }
                                w.get_mut(key.as_ref()).unwrap().entry(name.into()).or_insert_with(|| computed.clone());
                            }
                        }
                        computed
                    }
                };
                if !self.c.members.contains_key(key.as_ref()) {
                    self.c.members.insert(key.into_owned().into_boxed_str(), FxMap::default());
                }
                self.c.members.get_mut(&*self.class_key(fq)).unwrap().insert(name.into(), m.clone());
                m
            }
        };
        if all.0.is_empty() {
            return (Vec::new(), all.1);
        }
        if args.is_empty() {
            return (all.0.iter().filter(|m| self.visible(&m.sig)).cloned().collect(), all.1);
        }
        let env = self.env_of(t);
        if env.is_empty() {
            return (all.0.iter().filter(|m| self.visible(&m.sig)).cloned().collect(), all.1);
        }
        let mut out = Vec::with_capacity(all.0.len());
        for m in all.0.iter() {
            if !self.visible(&m.sig) {
                continue;
            }
            let menv = if m.env.is_empty() { Vec::new() } else { m.env.iter().map(|(k, v)| (k.clone(), subst(v, &env))).collect() };
            out.push(Mem { sig: m.sig.clone(), env: menv });
        }
        (out, all.1)
    }

    fn members_walk(&mut self, t: &Ty, name: &str, visible_only: bool) -> (Vec<Mem>, bool) {
        let Ty::Class { fq, .. } = t else { return (Vec::new(), false) };
        if self.class(fq).is_none() {
            return (Vec::new(), false);
        }
        let lin = self.lin(fq);
        let env = self.env_of(t);
        let mut out = Vec::new();
        for item in &lin.items {
            let item = subst(item, &env);
            let Ty::Class { fq: ifq, .. } = &item else { continue };
            let Some(c) = self.class(ifq) else { continue };
            let own = self.own_members(&c, name);
            if own.is_empty() {
                continue;
            }
            let ienv = self.env_of(&item);
            for s in own.iter() {
                if s.kind != SigKind::Ctor && (!visible_only || self.visible(s)) {
                    // (A function's own `T` is not the class's.)
                    let env = if s.tparams.is_empty() { ienv.clone() } else { ienv.iter().filter(|(k, _)| !s.tparams.iter().any(|t| **t == **k)).cloned().collect() };
                    out.push(Mem { sig: s.clone(), env });
                }
            }
        }
        (out, lin.complete && !(lin.any_missing && matches!(name, "equals" | "hashCode" | "toString")))
    }

    // --- what a file's imports offer ------------------------------------------------------

    /// Everything a name can mean at file level, from the file's imports and package.
    pub fn scan_scopes(&mut self, fs: &FileStub, name: &str) -> Rc<Scopes> {
        let cacheable = std::ptr::eq(fs, self.fs);
        if cacheable {
            if let Some(s) = self.scopes.get(name.as_bytes()) {
                return s.clone();
            }
        }
        let empty = self.c.empty.clone();
        let mut sc = Scopes { levels: [empty.clone(), empty.clone(), empty.clone(), empty.clone()], classes: Default::default(), exts: empty, unknown_explicit: false, unknown_star: false };
        // An import under another name hides the name it imports.
        let aliases = fs.imports.iter().any(|i| i.aliased);
        let hidden = |package: &str| {
            aliases
                && fs.imports.iter().any(|i| {
                    i.aliased
                        && if package.is_empty() {
                            &*i.path == name
                        } else {
                            i.path.len() == package.len() + 1 + name.len() && i.path.starts_with(package) && i.path.ends_with(name) && i.path.as_bytes()[package.len()] == b'.'
                        }
                })
        };
        // 0: explicit imports of this name.
        let mut l0: Vec<Arc<Sig>> = Vec::new();
        for imp in fs.imports.iter().filter(|i| !i.star && &*i.name == name) {
            let (pkg, last) = match imp.path.rfind('.') {
                Some(i) => (&imp.path[..i], &imp.path[i + 1..]),
                None => ("", &*imp.path),
            };
            let before = l0.len();
            self.package_callables(fs, pkg, last, &mut l0);
            let mut any = l0.len() > before;
            if self.classifier_exists(&imp.path) {
                sc.classes[0] = Some(imp.path.clone());
                any = true;
            } else if let Some(c) = self.class(pkg) {
                // A member of an object or companion, a Java static, an enum entry.
                let own = self.own_members(&c, last);
                for s in own.iter() {
                    l0.push(s.clone());
                    any = true;
                }
            }
            if !any {
                sc.unknown_explicit = true;
            }
        }
        if !l0.is_empty() {
            sc.levels[0] = Arc::new(l0);
        }
        // 1: the file's own package.
        if !hidden(&fs.package) {
            let h = self.pkg_hit(&fs.package, name);
            if h.proj.is_empty() {
                sc.levels[1] = h.lib.clone();
            } else {
                let mut l1 = Vec::new();
                self.hit_callables(fs, &h, &mut l1);
                sc.levels[1] = Arc::new(l1);
            }
            sc.classes[1] = h.class.clone();
        }
        // 2: star imports.
        let mut l2: Vec<Arc<Sig>> = Vec::new();
        // Two of them with a class of that name: it is of neither.
        let class = |fq: Box<str>, sc: &mut Scopes| {
            sc.unknown_star |= sc.classes[2].as_ref().is_some_and(|c| *c != fq);
            sc.classes[2] = Some(fq);
        };
        for imp in fs.imports.iter().filter(|i| i.star) {
            if hidden(&imp.path) {
                continue;
            }
            if self.w.has_package(&imp.path) {
                let h = self.pkg_hit(&imp.path, name);
                self.hit_callables(fs, &h, &mut l2);
                if let Some(fq) = &h.class {
                    class(fq.clone(), &mut sc);
                }
            } else if let Some(c) = self.class(&imp.path) {
                let own = self.own_members(&c, name);
                l2.extend(own.iter().cloned());
                let fq = format!("{}.{name}", imp.path);
                if self.classifier_exists(&fq) {
                    class(fq.into(), &mut sc);
                }
            } else {
                sc.unknown_star = true;
            }
        }
        if !l2.is_empty() {
            sc.levels[2] = Arc::new(l2);
        }
        // 3: default imports.
        if self.w.has_cp {
            match if aliases { None } else { self.default_hit(name) } {
                Some(h) => {
                    sc.levels[3] = h.sigs.clone();
                    sc.classes[3] = h.class.clone();
                }
                None => {
                    let mut l3: Vec<Arc<Sig>> = Vec::new();
                    for d in DEFAULT_IMPORTS {
                        if hidden(d) {
                            continue;
                        }
                        let h = self.pkg_hit(d, name);
                        self.hit_callables(fs, &h, &mut l3);
                        if sc.classes[3].is_none() {
                            sc.classes[3] = h.class.clone();
                        }
                    }
                    if !l3.is_empty() {
                        sc.levels[3] = Arc::new(l3);
                    }
                }
            }
        } else {
            sc.unknown_star = true;
        }
        let mut exts: Vec<Arc<Sig>> = Vec::new();
        for l in &sc.levels {
            for s in l.iter() {
                if s.recv.is_some() {
                    exts.push(s.clone());
                }
            }
        }
        if !exts.is_empty() {
            sc.exts = Arc::new(exts);
        }
        let sc = Rc::new(sc);
        if cacheable {
            self.scopes.insert(name.as_bytes().into(), sc.clone());
        }
        sc
    }

    /// The callables of a package's entry as seen from `fs`: another file's private
    /// declarations are not. For KMP `expect`/`actual` pairs across distinct KMP source sets
    /// (`commonMain`/`commonTest` + platform `*Main`/`*Test`), keep the `expect` declaration so
    /// sibling targets' `actual`s do not duplicate the signature and create ambiguity.
    fn hit_callables(&mut self, fs: &FileStub, h: &PkgHit, out: &mut Vec<Arc<Sig>>) {
        let mut has_kmp_expect = false;
        let mut all_kmp_actuals_valid = true;
        for &id in &h.proj {
            let d = self.w.decl(id);
            if d.flags & flag::PRIVATE != 0 && self.w.files[id.0 as usize].file != fs.file {
                continue;
            }
            if !self.w.can_see_file(fs.file, id.0) {
                continue;
            }
            let ss = &*self.w.files[id.0 as usize].source_set;
            if d.flags & flag::EXPECT != 0 && ss.starts_with("common") {
                has_kmp_expect = true;
            } else if d.flags & flag::ACTUAL != 0 && (ss.is_empty() || ss.starts_with("common") || !(ss.ends_with("Main") || ss.ends_with("Test"))) {
                all_kmp_actuals_valid = false;
            }
        }
        let dedup_kmp = has_kmp_expect && all_kmp_actuals_valid;
        for &id in &h.proj {
            let d = self.w.decl(id);
            if d.flags & flag::PRIVATE != 0 && self.w.files[id.0 as usize].file != fs.file {
                continue;
            }
            if !self.w.can_see_file(fs.file, id.0) {
                continue;
            }
            if dedup_kmp && d.flags & flag::ACTUAL != 0 {
                continue;
            }
            out.push(self.proj_sig(id));
        }
        out.extend(h.lib.iter().cloned());
    }

    /// The project's and the libraries' top-level functions and properties `package.name`,
    /// as seen from `fs` (another file's private declarations are not).
    fn package_callables(&mut self, fs: &FileStub, package: &str, name: &str, out: &mut Vec<Arc<Sig>>) {
        let h = self.pkg_hit(package, name);
        self.hit_callables(fs, &h, out);
    }

    // --- the scopes around a place in the file --------------------------------------------

    pub fn cursor(&self, at: u32) -> Cursor {
        Cursor { origin: at, n: at, below: at, stage: 0, phase: 0, outer: false, supers: 0, unbuilt: false, done: false }
    }

    /// A cursor that starts directly at phase 1 (implicit receivers and file), skipping local
    /// declarations when the caller only inspects receivers.
    pub(crate) fn recv_cursor(&self, at: u32) -> Cursor {
        Cursor { origin: at, n: at, below: at, stage: 0, phase: 1, outer: false, supers: 0, unbuilt: false, done: false }
    }

    fn decl_index(&mut self) -> &FxMap<u32, u32> {
        if self.node_decl.is_none() {
            let m = self.fs.decls.iter().enumerate().filter(|(_, d)| d.node != NONE).map(|(i, d)| (d.node, i as u32)).collect();
            self.node_decl = Some(m);
        }
        self.node_decl.as_ref().unwrap()
    }

    /// The stub of a declaration node of this file (not for local declarations).
    pub fn decl_of_node(&mut self, n: u32) -> Option<u32> {
        self.decl_index().get(&n).copied()
    }

    /// The node a project declaration of this file was read from.
    pub fn node_of_sig(&self, s: &Sig) -> Option<u32> {
        let id = s.decl?;
        let fsd = &self.w.files[id.0 as usize];
        if fsd.file != self.fs.file {
            return None;
        }
        Some(fsd.decls[id.1 as usize].node)
    }

    fn local_names(&self, container: u32, before: u32, name: &[u8], out: &mut Vec<Local>) {
        let f = self.f;
        for c in f.tree.children(container) {
            if c >= before {
                break;
            }
            match f.tree.k(c) {
                K::Property if f.name(c).map(name_b) == Some(name_b(name)) => out.push(Local::Var(c)),
                K::Fun if f.name(c).map(name_b) == Some(name_b(name)) => out.push(Local::Fun(c)),
                K::Class | K::ObjectDeclaration if f.name(c).map(name_b) == Some(name_b(name)) => out.push(Local::Class(c)),
                K::DestructuringDeclaration => {
                    for e in f.tree.children(c) {
                        if f.tree.k(e) == K::DestructuringEntry && f.name(e).map(name_b) == Some(name_b(name)) {
                            out.push(Local::Var(e));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// `name` of `context(name: Type)` before a function or property.
    fn context_param_named(&self, owner: u32, name: &[u8]) -> Option<u32> {
        let f = self.f;
        let list = f.tree.child(f.tree.child(owner, K::ModifierList)?, K::ContextReceiverList)?;
        f.tree.children(list).find(|&p| f.tree.k(p) == K::ValueParameter && f.name(p).map(name_b) == Some(name_b(name)))
    }

    fn param_named(&self, owner: u32, name: &[u8]) -> Option<u32> {
        let f = self.f;
        let list = f.tree.child(owner, K::ValueParameterList)?;
        for p in f.tree.children(list) {
            if f.tree.k(p) != K::ValueParameter {
                continue;
            }
            if f.name(p).map(name_b) == Some(name_b(name)) {
                return Some(p);
            }
            // A destructuring parameter: `{ (a, b) -> }`.
            if let Some(d) = f.tree.child(p, K::DestructuringDeclaration) {
                for e in f.tree.children(d) {
                    if f.tree.k(e) == K::DestructuringEntry && f.name(e).map(name_b) == Some(name_b(name)) {
                        return Some(e);
                    }
                }
            }
        }
        None
    }

    /// The implicit receiver a class-like node of this file gives its body.
    pub fn class_recv(&mut self, class: u32) -> Recv {
        if let Some(r) = self.recvs.get(&class) {
            return r.clone();
        }
        let r = match self.class_fq_of_node(class) {
            Some(fq) if self.classifier(&fq).is_some() => Recv { ty: self.self_type(&fq), node: Some(class), outer: false },
            _ => Recv { ty: Ty::Unknown, node: Some(class), outer: false },
        };
        self.recvs.insert(class, r.clone());
        r
    }

    /// Whether a class is private, or internal to a library.
    fn is_hidden_class(&mut self, fq: &str) -> bool {
        match self.class(fq) {
            Some(Cls::Proj(id)) => self.w.decl(id).flags & flag::PRIVATE != 0,
            Some(Cls::Lib(l)) => l.flags & (cp::class_flags::PRIVATE | cp::class_flags::INTERNAL) != 0,
            None => false,
        }
    }

    /// The next scope that may declare `name`, in the order the compiler looks: every local
    /// scope from the innermost out (a local declaration wins over a member even of a class
    /// declared inside its function), then the implicit receivers from the innermost out (with a
    /// class's, the constructor's `val`s its initializers see), then the file. `None` after the file.
    pub fn next_level(&mut self, cur: &mut Cursor, name: &[u8]) -> Option<Level> {
        let f = self.f;
        if cur.done {
            return None;
        }
        loop {
            // Stages finish what the node at `cur.n` still has to offer before moving up.
            if cur.stage != 0 {
                let n = cur.n;
                let stage = cur.stage;
                cur.stage = 0;
                if cur.phase == 0 {
                    continue;
                }
                match (f.tree.k(n), stage) {
                    (K::FunctionLiteral, 1) => {
                        let lambda = f.tree.parent_of(n).unwrap_or(n);
                        let sig = self.lambda_sig(lambda);
                        if !sig.known {
                            return Some(Level::Unknown(self.why(Why::Lambda)));
                        }
                        if let Some(r) = &sig.recv {
                            return Some(Level::Recv(Recv { ty: r.clone(), node: None, outer: false }));
                        }
                    }
                    (K::Fun | K::Property, 1) => {
                        let (recv, _) = stub::receiver_and_type(f, n);
                        if let Some(r) = recv {
                            // A parameter's default or the receiver type itself is outside `this`.
                            let t = self.type_of_ref(r);
                            return Some(Level::Recv(Recv { ty: t, node: None, outer: false }));
                        }
                    }
                    (K::Class | K::ObjectDeclaration | K::EnumEntry, 1) => {
                        cur.stage = 2;
                        // (An object is there for its nested classes too.)
                        let outer = (cur.outer || std::mem::take(&mut cur.unbuilt)) && f.tree.k(n) != K::ObjectDeclaration;
                        // Whoever looks for `this` itself wants none that is not there.
                        if outer && name == b"\0this" {
                            continue;
                        }
                        let r = self.class_recv(n);
                        return Some(Level::Recv(Recv { outer, ..r }));
                    }
                    (K::Class | K::ObjectDeclaration | K::EnumEntry, 2) => {
                        cur.stage = 3;
                        // The companion object's members are in scope in the class.
                        if let Some(body) = f.tree.child(n, K::ClassBody) {
                            let comp = f.tree.children(body).find(|&c| f.tree.k(c) == K::ObjectDeclaration && crate::rules::psi::is_companion(f, c));
                            if let Some(comp) = comp {
                                let r = self.class_recv(comp);
                                return Some(Level::Recv(r));
                            }
                        }
                    }
                    (K::Class | K::ObjectDeclaration | K::EnumEntry, 3) => {
                        // And those of its superclasses' companions.
                        let supers = self.super_companions(n);
                        if let Some(ty) = supers.get(cur.supers) {
                            cur.stage = 3;
                            cur.supers += 1;
                            return Some(Level::Recv(Recv { ty: ty.clone(), node: None, outer: false }));
                        }
                        cur.supers = 0;
                    }
                    _ => {}
                }
                continue;
            }
            let Some(p) = f.tree.parent_of(cur.n) else {
                if cur.phase == 0 {
                    cur.phase = 1;
                    cur.n = cur.origin;
                    cur.below = cur.origin;
                    continue;
                }
                cur.done = true;
                return Some(Level::File);
            };
            let from = cur.n;
            let below = cur.below;
            cur.below = from;
            cur.n = p;
            if cur.phase == 1 {
                cur.outer |= is_nested(f, from);
                match f.tree.k(p) {
                    K::FunctionLiteral => cur.stage = 1,
                    K::Fun => {
                        let in_signature = f.tree.k(from) == K::TypeReference || f.tree.k(from) == K::TypeParameterList || f.tree.k(from) == K::ModifierList;
                        if !in_signature {
                            cur.stage = 1;
                        }
                    }
                    K::Property => {
                        if f.tree.k(from) != K::TypeReference && f.tree.k(from) != K::ModifierList {
                            cur.stage = 1;
                        }
                    }
                    K::Class | K::ObjectDeclaration | K::EnumEntry => match f.tree.k(from) {
                        K::ClassBody => {
                            cur.stage = 1;
                            if let Some(prm) = self.initializer_param(p, below, cur.origin, name).filter(|&prm| self.is_property_param(prm)) {
                                return Some(Level::Locals(vec![Local::CtorParam(prm)]));
                            }
                        }
                        K::SuperTypeList | K::PrimaryConstructor => cur.stage = 2,
                        _ => {}
                    },
                    K::SecondaryConstructor => cur.unbuilt = matches!(f.tree.k(from), K::ValueParameterList | K::ConstructorDelegationCall),
                    _ => {}
                }
                continue;
            }
            // Nothing is called `_`.
            if name_b(name) == b"_" {
                continue;
            }
            match f.tree.k(p) {
                K::Block => {
                    let mut ls = Vec::new();
                    self.local_names(p, from, name, &mut ls);
                    if !ls.is_empty() {
                        return Some(Level::Locals(ls));
                    }
                }
                K::FunctionLiteral => {
                    cur.stage = 1;
                    let has_params = f.tree.child(p, K::ValueParameterList).is_some() || f.own_token(p, T::Arrow).is_some();
                    if let Some(prm) = self.param_named(p, name) {
                        return Some(Level::Locals(vec![Local::Var(prm)]));
                    }
                    if !has_params && name == b"it" {
                        let lambda = f.tree.parent_of(p).unwrap_or(p);
                        let sig = self.lambda_sig(lambda);
                        if !sig.known {
                            return Some(Level::Unknown(self.why(Why::Lambda)));
                        }
                        if sig.arity == 1 {
                            return Some(Level::Locals(vec![Local::It(lambda)]));
                        }
                    }
                }
                K::Fun => {
                    // From the receiver type or a parameter's type: neither parameters nor `this`.
                    let in_signature = f.tree.k(from) == K::TypeReference || f.tree.k(from) == K::TypeParameterList || f.tree.k(from) == K::ModifierList;
                    if !in_signature {
                        cur.stage = 1;
                        // (In a default value too the name is a later parameter's: an error.)
                        if let Some(prm) = self.param_named(p, name).or_else(|| self.context_param_named(p, name)) {
                            return Some(Level::Locals(vec![Local::Var(prm)]));
                        }
                    }
                }
                K::SecondaryConstructor | K::PrimaryConstructor => {
                    if let Some(prm) = self.param_named(p, name) {
                        return Some(Level::Locals(vec![Local::Var(prm)]));
                    }
                }
                K::PropertyAccessor => {
                    if let Some(prm) = self.param_named(p, name) {
                        return Some(Level::Locals(vec![Local::Var(prm)]));
                    }
                    if name == b"field" {
                        return Some(Level::Locals(vec![Local::Field]));
                    }
                }
                K::Property => {
                    if f.tree.k(from) != K::TypeReference && f.tree.k(from) != K::ModifierList {
                        cur.stage = 1;
                        if let Some(prm) = self.context_param_named(p, name) {
                            return Some(Level::Locals(vec![Local::Var(prm)]));
                        }
                    }
                }
                K::For => {
                    if f.tree.k(from) == K::Body {
                        for c in f.tree.children(p) {
                            match f.tree.k(c) {
                                K::ValueParameter if f.name(c).map(name_b) == Some(name_b(name)) => return Some(Level::Locals(vec![Local::Var(c)])),
                                K::ValueParameter | K::DestructuringDeclaration => {
                                    for e in f.tree.descendants(c) {
                                        if f.tree.k(e) == K::DestructuringEntry && f.name(e).map(name_b) == Some(name_b(name)) {
                                            return Some(Level::Locals(vec![Local::Var(e)]));
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                // `do { val x = … } while (x)`: the condition sees what the body declares.
                K::DoWhile if f.tree.k(from) != K::Body => {
                    let block = f.tree.child(p, K::Body).and_then(|b| f.tree.child(b, K::Block));
                    let mut ls = Vec::new();
                    if let Some(b) = block {
                        self.local_names(b, u32::MAX, name, &mut ls);
                    }
                    if !ls.is_empty() {
                        return Some(Level::Locals(ls));
                    }
                }
                K::When => {
                    if let Some(subject) = f.tree.child(p, K::Property) {
                        if subject != from && f.name(subject).map(name_b) == Some(name_b(name)) {
                            return Some(Level::Locals(vec![Local::Var(subject)]));
                        }
                    }
                }
                K::Catch => {
                    if let Some(prm) = self.param_named(p, name) {
                        return Some(Level::Locals(vec![Local::Var(prm)]));
                    }
                }
                K::Class | K::ObjectDeclaration | K::EnumEntry => {
                    let primary = f.tree.child(p, K::PrimaryConstructor);
                    match f.tree.k(from) {
                        K::ClassBody => {
                            cur.stage = 1;
                            // (One that is a property too comes with the class's members.)
                            if let Some(prm) = self.initializer_param(p, below, cur.origin, name).filter(|&prm| !self.is_property_param(prm)) {
                                return Some(Level::Locals(vec![Local::CtorParam(prm)]));
                            }
                        }
                        K::SuperTypeList => {
                            // Supertype constructor arguments and delegates: the constructor's
                            // parameters, no `this`; the companion still.
                            cur.stage = 2;
                            if let Some(prm) = primary.and_then(|pc| self.param_named(pc, name)) {
                                return Some(Level::Locals(vec![Local::CtorParam(prm)]));
                            }
                        }
                        K::PrimaryConstructor => cur.stage = 2,
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    /// The primary constructor's parameter `name` of the class `class`, where `at` is in what sees it:
    /// an initializer (a property's value or delegate, an `init` block), `member` of the class's body.
    fn initializer_param(&self, class: u32, member: u32, at: u32, name: &[u8]) -> Option<u32> {
        let f = self.f;
        let init = match f.tree.k(member) {
            K::ClassInitializer => true,
            K::Property => self.in_initializer_of(at, member),
            _ => false,
        };
        self.param_named(f.tree.child(class, K::PrimaryConstructor).filter(|_| init)?, name)
    }

    /// The `val` or `var` of a primary constructor that `name` at `at` is, in an initializer of its
    /// class, where no receiver is nearer.
    fn initializer_property(&self, at: u32, name: &[u8]) -> Option<u32> {
        let f = self.f;
        let mut member = at;
        while let Some(body) = f.tree.parent_of(member) {
            if f.tree.k(body) == K::ClassBody {
                let class = f.tree.parent_of(body)?;
                if let Some(prm) = self.initializer_param(class, member, at, name) {
                    return self.is_property_param(prm).then_some(prm);
                }
            }
            member = body;
        }
        None
    }

    fn is_property_param(&self, prm: u32) -> bool {
        self.f.own_token(prm, T::Val).is_some() || self.f.own_token(prm, T::Var).is_some()
    }

    /// Whether an object is known, and not private to its class.
    fn is_open_object(&mut self, object: &Ty) -> bool {
        ty::fq_of(object).is_some_and(|fq| self.class(fq).is_some() && !self.is_hidden_class(fq))
    }

    /// The companion objects of the superclasses of a class-like node of this file, the nearest first.
    /// (An interface's is not in the scope of what implements it.)
    fn super_companions(&mut self, class: u32) -> Rc<Vec<Ty>> {
        if let Some(c) = self.super_comps.get(&class) {
            return c.clone();
        }
        let mut out = Vec::new();
        for t in self.node_supers(class).0 {
            let Some(fq) = ty::fq_of(&t) else { continue };
            let lin = self.lin(fq);
            for item in lin.items.iter().filter_map(ty::fq_of) {
                let companion = self.object_type(item);
                if companion != Ty::Unknown && !ty::is_class(&companion, item) && !self.is_interface(item) && self.is_open_object(&companion) && !out.contains(&companion) {
                    out.push(companion);
                }
            }
        }
        let out = Rc::new(out);
        self.super_comps.insert(class, out.clone());
        out
    }

    /// Whether `n` is inside the value or delegate of the member property `prop` (not in one of
    /// its accessors).
    pub fn in_initializer_of(&self, n: u32, prop: u32) -> bool {
        let f = self.f;
        let mut c = n;
        while let Some(p) = f.tree.parent_of(c) {
            if p == prop {
                return f.tree.k(c) != K::PropertyAccessor;
            }
            c = p;
        }
        false
    }

    // --- implicit receivers' members ------------------------------------------------------

    /// The supertypes a class-like node of this file names, and whether all resolved.
    pub fn node_supers(&mut self, class: u32) -> (Vec<Ty>, bool) {
        let f = self.f;
        let mut out = Vec::new();
        let mut complete = true;
        if f.tree.k(class) == K::EnumEntry {
            // An entry with a body is an anonymous subclass of the enum.
            if let Some(en) = f.tree.ancestor(class, &[K::Class]) {
                match self.class_fq_of_node(en) {
                    Some(fq) => out.push(self.self_type(&fq)),
                    None => complete = false,
                }
            }
            return (out, complete);
        }
        if let Some(list) = f.tree.child(class, K::SuperTypeList) {
            for e in f.tree.children(list) {
                if let Some(t) = f.tree.child(e, K::TypeReference) {
                    let ty = self.type_of_ref(t);
                    if matches!(ty, Ty::Class { .. }) {
                        out.push(ty);
                    } else {
                        complete = false;
                    }
                }
            }
        }
        (out, complete)
    }

    /// The declarations named `name` in the body of a class-like node of this file: properties
    /// (the primary constructor's too), functions, nested classes and objects, enum entries.
    pub fn node_members(&self, class: u32, name: &[u8]) -> Vec<u32> {
        let f = self.f;
        let mut out = Vec::new();
        let want = name_b(name);
        if let Some(pc) = f.tree.child(class, K::PrimaryConstructor) {
            for p in crate::rules::psi::value_params(f, pc) {
                if (f.own_token(p, T::Val).is_some() || f.own_token(p, T::Var).is_some()) && f.name(p).map(name_b) == Some(want) {
                    out.push(p);
                }
            }
        }
        if let Some(body) = f.tree.child(class, K::ClassBody) {
            for c in f.tree.children(body) {
                if matches!(f.tree.k(c), K::Property | K::Fun | K::Class | K::ObjectDeclaration | K::EnumEntry) && f.name(c).map(name_b) == Some(want) {
                    out.push(c);
                }
            }
        }
        out
    }
}
