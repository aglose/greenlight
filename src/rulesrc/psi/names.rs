//! `FqName`, `Name` and `ImportPath` as run-time values, and their members. Owner: P-psi.
//!
//! Values by value (`equals` and `hashCode` on the string, as the compiler's classes define
//! them); `toString()` is `asString()` (`FqName`, `Name`) and `ImportPath.toString()` is
//! `pathStr` with ` as alias` (the member dump's `importPath` key proves it).

use crate::rulesrc::allow::{Args, Arity, BuiltinClass, BuiltinFn, Evidence, Gens, Host, HostClass, MemberKind, Owner, Row, RowStatus, Source, Table};
use crate::rulesrc::ir::ClassRef;
use crate::rulesrc::spec::Stop;
use crate::rulesrc::value::{HostValue, KStr, Unwind, Value};
use std::any::Any;
use std::rc::Rc;

/// An `FqName` or a `Name`.
pub struct NameValue {
    pub fq: bool,
    pub s: String,
}

impl HostValue for NameValue {
    fn class(&self) -> ClassRef {
        ClassRef::Host(if self.fq { HostClass::FqName } else { HostClass::Name })
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        Some(other.as_any().downcast_ref::<NameValue>().is_some_and(|o| o.fq == self.fq && o.s == self.s))
    }

    fn host_hash(&self) -> Option<u64> {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ self.fq as u64;
        for b in self.s.bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        Some(h)
    }

    fn to_kstring(&self) -> Option<KStr> {
        Some(KStr::new(&self.s))
    }
}

/// An `ImportPath`.
pub struct ImportPathValue {
    pub fq: String,
    pub all_under: bool,
    pub alias: Option<String>,
}

impl ImportPathValue {
    pub fn path_str(&self) -> String {
        if self.all_under {
            format!("{}.*", self.fq)
        } else {
            self.fq.clone()
        }
    }
}

impl HostValue for ImportPathValue {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::ImportPath)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        Some(other.as_any().downcast_ref::<ImportPathValue>().is_some_and(|o| o.fq == self.fq && o.all_under == self.all_under && o.alias == self.alias))
    }

    fn host_hash(&self) -> Option<u64> {
        NameValue { fq: true, s: self.to_string_value() }.host_hash()
    }

    fn to_kstring(&self) -> Option<KStr> {
        Some(KStr::new(&self.to_string_value()))
    }
}

impl ImportPathValue {
    fn to_string_value(&self) -> String {
        match &self.alias {
            Some(a) => format!("{} as {a}", self.path_str()),
            None => self.path_str(),
        }
    }
}

/// A `TextRange` (UTF-16 offsets).
pub struct TextRangeValue {
    pub start: u32,
    pub end: u32,
}

impl HostValue for TextRangeValue {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::TextRange)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        Some(other.as_any().downcast_ref::<TextRangeValue>().is_some_and(|o| o.start == self.start && o.end == self.end))
    }

    fn host_hash(&self) -> Option<u64> {
        Some(((self.start as u64) << 32) | self.end as u64)
    }

    /// `TextRange.toString()`: `(start,end)`.
    fn to_kstring(&self) -> Option<KStr> {
        Some(KStr::new(&format!("({},{})", self.start, self.end)))
    }
}

/// `startOffset` (0), `endOffset` (1), `length` (2), `isEmpty` (3).
fn range_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let r = match a.recv.as_ref() {
        Some(Value::Host(v)) => v.as_any().downcast_ref::<TextRangeValue>(),
        _ => None,
    };
    let Some(r) = r else { return Err(bad(h, "a TextRange member")) };
    Ok(match a.data {
        0 => Value::Int(r.start as i32),
        1 => Value::Int(r.end as i32),
        2 => Value::Int((r.end - r.start) as i32),
        _ => Value::Bool(r.start >= r.end),
    })
}

/// IntelliJ's `TextRange.contains(offset)`: `start <= offset < end` (the member dump's
/// `textRange.contains`).
pub fn range_contains_offset(start: u32, end: u32, offset: i64) -> bool {
    start as i64 <= offset && offset < end as i64
}

/// IntelliJ's `TextRange.contains(range)`: `start <= range.start && range.end <= end` (the member
/// dump's `textRange.containsRange`).
pub fn range_contains_range(start: u32, end: u32, s: u32, e: u32) -> bool {
    start <= s && e <= end
}

/// `TextRange.contains(Int)` and `contains(TextRange)` (`offset in range`).
fn range_contains(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let r = match a.recv.as_ref() {
        Some(Value::Host(v)) => v.as_any().downcast_ref::<TextRangeValue>(),
        _ => None,
    };
    let Some(r) = r else { return Err(bad(h, "TextRange.contains")) };
    match a.get(0) {
        Some(Value::Int(off)) => Ok(Value::Bool(range_contains_offset(r.start, r.end, *off as i64))),
        Some(Value::Host(v)) => match v.as_any().downcast_ref::<TextRangeValue>() {
            Some(o) => Ok(Value::Bool(range_contains_range(r.start, r.end, o.start, o.end))),
            None => Err(bad(h, "TextRange.contains of an argument")),
        },
        _ => Err(bad(h, "TextRange.contains of an argument")),
    }
}

pub fn fq(s: String) -> Value {
    Value::Host(Rc::new(NameValue { fq: true, s }))
}

pub fn name(s: String) -> Value {
    Value::Host(Rc::new(NameValue { fq: false, s }))
}

fn this_name<'a>(a: &'a Args<'_>) -> Option<&'a NameValue> {
    match a.recv.as_ref() {
        Some(Value::Host(v)) => v.as_any().downcast_ref::<NameValue>(),
        _ => None,
    }
}

fn this_path<'a>(a: &'a Args<'_>) -> Option<&'a ImportPathValue> {
    match a.recv.as_ref() {
        Some(Value::Host(v)) => v.as_any().downcast_ref::<ImportPathValue>(),
        _ => None,
    }
}

fn bad(h: &dyn Host, what: &str) -> Unwind {
    h.stop(Stop::unsupported(format!("{what} on a value of another class")))
}

/// `asString()` (both), `FqName.shortName()` (1), `FqName.parent()` (2), `FqName.isRoot` (3),
/// `Name.identifier` (4; a special name `<...>` stops), `Name.isSpecial` (5).
fn name_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(v) = this_name(&a) else { return Err(bad(h, "a name member")) };
    Ok(match a.data {
        0 => Value::Str(KStr::new(&v.s)),
        1 => name(v.s.rsplit('.').next().unwrap_or("").to_string()),
        2 => fq(v.s.rsplit_once('.').map_or(String::new(), |(p, _)| p.to_string())),
        3 => Value::Bool(v.s.is_empty()),
        4 => {
            if v.s.starts_with('<') {
                return Err(h.stop(Stop::unsupported(format!("Name.identifier of the special name {}", v.s))));
            }
            Value::Str(KStr::new(&v.s))
        }
        _ => Value::Bool(v.s.starts_with('<')),
    })
}

/// `pathStr` (0), `fqName` (1), `isAllUnder` (2), `alias` (3), `hasAlias()` (4).
fn path_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(p) = this_path(&a) else { return Err(bad(h, "an ImportPath member")) };
    Ok(match a.data {
        0 => Value::Str(KStr::new(&p.path_str())),
        1 => fq(p.fq.clone()),
        2 => Value::Bool(p.all_under),
        3 => p.alias.clone().map_or(Value::Null, name),
        _ => Value::Bool(p.alias.is_some()),
    })
}

fn row(owner: HostClass, name: &'static str, kind: MemberKind, f: BuiltinFn, data: u32, verified: bool, doc: &'static str) -> Row {
    Row {
        source: Source::Psi,
        owner: Owner::Class(ClassRef::Host(owner)),
        name,
        kind,
        arity: Arity::exactly(0),
        params: &[],
        extension: false,
        import: None,
        gens: Gens::Both,
        status: if verified { RowStatus::Verified } else { RowStatus::Unverified },
        evidence: if verified { Evidence::MemberDump } else { Evidence::None },
        inline: false,
        f,
        data,
        doc,
        implicit: None,
    }
}

/// `javaClass` (0): the run-time class of a project instance or a PSI element; `KClass.java` /
/// `Class.kotlin` (1): the same class; `simpleName` (2): its simple name. Only classes whose JVM
/// name is known exactly: a project class (its declared name) and a PSI class (the compiler's
/// implementation class, `PsiClass::name`, which the member dump and the walk goldens print as
/// `javaClass.simpleName` for every element). Any other value (a `String`, a collection whose
/// JVM class depends on how it was made, a host value) stops.
fn class_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let this = a.this();
    let known = |c: ClassRef| matches!(c, ClassRef::Project(_) | ClassRef::Psi(_));
    match a.data {
        0 => {
            let c = h.class_of(&this);
            if matches!(this, Value::Obj(_) | Value::Psi(_)) && known(c) {
                Ok(Value::Class(c))
            } else {
                Err(h.stop(Stop::unsupported(format!("javaClass of a {}", h.class_name(c)))))
            }
        }
        1 => match this {
            Value::Class(_) => Ok(this),
            _ => Err(bad(h, "KClass.java")),
        },
        _ => match this {
            Value::Class(c) if known(c) => {
                let n = h.class_name(c);
                Ok(Value::Str(KStr::new(n.rsplit('.').next().unwrap_or(&n))))
            }
            Value::Class(c) => Err(h.stop(Stop::unsupported(format!("simpleName of {}", h.class_name(c))))),
            _ => Err(bad(h, "simpleName")),
        },
    }
}

/// `FqName(String)` (0) and `Name.identifier(String)` (1): neither validates its text (the typed
/// probe's `Name.identifier("Map.Entry")`).
fn name_new(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(Value::Str(s)) = a.get(0) else { return Err(bad(h, if a.data == 0 { "FqName(…)" } else { "Name.identifier" })) };
    let Some(s) = s.as_str().map(str::to_string) else { return Err(bad(h, "a name")) };
    Ok(if a.data == 0 { fq(s) } else { name(s) })
}

/// An `ASTNode` view of a PSI element (`PsiElement.node`).
pub struct AstNodeValue {
    pub id: super::PsiId,
}

impl HostValue for AstNodeValue {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::AstNode)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        Some(other.as_any().downcast_ref::<AstNodeValue>().is_some_and(|o| o.id == self.id))
    }

    fn host_hash(&self) -> Option<u64> {
        Some(self.id as u64)
    }
}

fn psi_node(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(Value::Psi(n)) = a.recv else { return Err(bad(h, "PsiElement.node")) };
    Ok(Value::Host(Rc::new(AstNodeValue { id: n })))
}

/// `ASTNode.elementType` (0), `text` / `chars` (1), `psi` (2), `startOffset` (3), `textLength` (4).
fn ast_node_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let node = match a.recv.as_ref() {
        Some(Value::Host(v)) => v.as_any().downcast_ref::<AstNodeValue>(),
        _ => None,
    };
    let Some(node) = node else { return Err(bad(h, "an ASTNode member")) };
    let Some(cx) = h.file() else { return Err(h.stop(Stop::unsupported("ASTNode member outside a file"))) };
    Ok(match a.data {
        0 => Value::ElementType(cx.view.element_type(node.id)),
        1 => Value::Str(KStr::new(&super::query::Q::new(&cx).text(node.id))),
        2 => Value::Psi(node.id),
        3 => Value::Int(cx.view.text_range(node.id).0 as i32),
        _ => {
            let (s, e) = cx.view.text_range(node.id);
            Value::Int((e - s) as i32)
        }
    })
}

/// A `VirtualFile` view of a `KtFile` (`KtFile.virtualFile`).
pub struct VirtualFileValue {
    pub path: String,
}

impl HostValue for VirtualFileValue {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::VirtualFile)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        Some(other.as_any().downcast_ref::<VirtualFileValue>().is_some_and(|o| o.path == self.path))
    }

    fn host_hash(&self) -> Option<u64> {
        NameValue { fq: true, s: self.path.clone() }.host_hash()
    }

    fn to_kstring(&self) -> Option<KStr> {
        Some(KStr::new(&self.path))
    }
}

fn psi_virtual_file(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(Value::Psi(_)) = a.recv else { return Err(bad(h, "PsiFile.virtualFile")) };
    let Some(cx) = h.file() else { return Err(h.stop(Stop::unsupported("virtualFile outside a file"))) };
    let path = super::members::absolute(&cx);
    Ok(Value::Host(Rc::new(VirtualFileValue { path })))
}

fn virtual_file_member(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let vf = match a.recv.as_ref() {
        Some(Value::Host(v)) => v.as_any().downcast_ref::<VirtualFileValue>(),
        _ => None,
    };
    let Some(vf) = vf else { return Err(bad(h, "a VirtualFile member")) };
    Ok(match a.data {
        0 => Value::Str(KStr::new(&vf.path)),
        _ => Value::Str(KStr::new(vf.path.rsplit('/').next().unwrap_or(&vf.path))),
    })
}

/// `org.jetbrains.kotlin.descriptors.annotations.AnnotationUseSiteTarget`.
pub struct UseSiteTargetValue {
    pub render_name: &'static str,
}

impl HostValue for UseSiteTargetValue {
    fn class(&self) -> ClassRef {
        ClassRef::Host(HostClass::AnnotationUseSiteTarget)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn host_eq(&self, other: &dyn HostValue) -> Option<bool> {
        Some(other.as_any().downcast_ref::<UseSiteTargetValue>().is_some_and(|o| o.render_name == self.render_name))
    }

    fn host_hash(&self) -> Option<u64> {
        NameValue { fq: false, s: self.render_name.to_string() }.host_hash()
    }

    fn to_kstring(&self) -> Option<KStr> {
        Some(KStr::new(self.render_name))
    }
}

fn psi_get_use_site_target(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let Some(Value::Psi(n)) = a.recv else { return Err(bad(h, "getAnnotationUseSiteTarget")) };
    let Some(cx) = h.file() else { return Err(h.stop(Stop::unsupported("getAnnotationUseSiteTarget outside a file"))) };
    let txt = super::query::Q::new(&cx).text(n);
    let render_name = match txt.trim() {
        "field" => "field",
        "file" => "file",
        "property" => "property",
        "get" => "get",
        "set" => "set",
        "receiver" => "receiver",
        "param" => "param",
        "setparam" => "setparam",
        "delegate" => "delegate",
        _ => return Ok(Value::Null),
    };
    Ok(Value::Host(Rc::new(UseSiteTargetValue { render_name })))
}

fn use_site_render_name(h: &mut dyn Host, a: Args<'_>) -> Result<Value, Unwind> {
    let u = match a.recv.as_ref() {
        Some(Value::Host(v)) => v.as_any().downcast_ref::<UseSiteTargetValue>(),
        _ => None,
    };
    let Some(u) = u else { return Err(bad(h, "AnnotationUseSiteTarget.renderName")) };
    Ok(Value::Str(KStr::new(u.render_name)))
}

pub fn register(t: &mut Table) {
    use HostClass::{FqName, ImportPath, Name};
    // 2.x, the typed probe (`ClassId(FqName("kotlin"), Name.identifier("Boolean"))`).
    let v2 = Gens::Only(crate::rulesrc::spec::ApiGen::V2);
    t.add(Row { arity: Arity::exactly(1), gens: v2, evidence: Evidence::Probe, ..row(FqName, "FqName", MemberKind::Constructor, name_new, 0, true, "FqName(String): the dotted name as given") });
    t.add(Row { arity: Arity::exactly(1), gens: v2, evidence: Evidence::Probe, ..row(Name, "identifier", MemberKind::Static, name_new, 1, true, "Name.identifier(String): the name as given (not validated)") });
    let class = |owner: BuiltinClass, name: &'static str, data: u32, extension: bool, doc: &'static str| Row {
        owner: Owner::Class(ClassRef::Builtin(owner)),
        extension,
        ..row(FqName, name, MemberKind::Property, class_member, data, true, doc)
    };
    t.add(class(BuiltinClass::Any, "javaClass", 0, true, "the run-time class of a project instance or a PSI element (others stop)"));
    t.add(class(BuiltinClass::KClass, "java", 1, false, "the same class"));
    t.add(class(BuiltinClass::KClass, "kotlin", 1, false, "the same class"));
    t.add(class(BuiltinClass::KClass, "simpleName", 2, false, "a project class's name, a PSI element's implementation class (others stop)"));
    use MemberKind::{Method, Property};
    // Proven by the dump: `importedFqName`, `.shortName`, `.parent` and `importPath`,
    // `importPath.pathStr` print these.
    t.add(row(FqName, "asString", Method, name_member, 0, true, "the dotted name"));
    t.add(row(FqName, "shortName", Method, name_member, 1, true, "the last segment"));
    t.add(row(FqName, "parent", Method, name_member, 2, true, "without the last segment"));
    t.add(row(FqName, "isRoot", Property, name_member, 3, true, "the empty name"));
    t.add(row(Name, "asString", Method, name_member, 0, true, "the name"));
    t.add(row(Name, "identifier", Property, name_member, 4, true, "the name; a special name stops (the dump's `argumentName.identifier`)"));
    t.add(row(Name, "isSpecial", Property, name_member, 5, true, "`<...>`"));
    t.add(row(ImportPath, "pathStr", Property, path_member, 0, true, "`a.b.C` or `a.b.*`"));
    t.add(row(ImportPath, "fqName", Property, path_member, 1, true, "the imported name"));
    t.add(row(ImportPath, "isAllUnder", Property, path_member, 2, true, "`.*`"));
    t.add(row(ImportPath, "alias", Property, path_member, 3, true, "the `as` name"));
    t.add(row(ImportPath, "hasAlias", Method, path_member, 4, true, "an `as` name"));
    if let Some(psi_elem) = super::classes::by_name("PsiElement") {
        t.add(Row {
            owner: Owner::Class(ClassRef::Psi(psi_elem)),
            ..row(HostClass::AstNode, "node", Property, psi_node, 0, true, "PsiElement.node: the backing ASTNode")
        });
    }
    t.add(row(HostClass::AstNode, "elementType", Property, ast_node_member, 0, true, "ASTNode.elementType"));
    t.add(row(HostClass::AstNode, "text", Property, ast_node_member, 1, true, "ASTNode.text"));
    t.add(row(HostClass::AstNode, "chars", Property, ast_node_member, 1, true, "ASTNode.chars (CharSequence text)"));
    t.add(row(HostClass::AstNode, "psi", Property, ast_node_member, 2, true, "ASTNode.psi"));
    t.add(row(HostClass::AstNode, "startOffset", Property, ast_node_member, 3, true, "ASTNode.startOffset"));
    t.add(row(HostClass::AstNode, "textLength", Property, ast_node_member, 4, true, "ASTNode.textLength"));
    if let Some(psi_file) = super::classes::by_name("PsiFile") {
        t.add(Row {
            owner: Owner::Class(ClassRef::Psi(psi_file)),
            ..row(HostClass::VirtualFile, "virtualFile", Property, psi_virtual_file, 0, true, "PsiFile.virtualFile")
        });
    }
    t.add(row(HostClass::VirtualFile, "path", Property, virtual_file_member, 0, true, "VirtualFile.path"));
    t.add(row(HostClass::VirtualFile, "name", Property, virtual_file_member, 1, true, "VirtualFile.name"));
    if let Some(use_site) = super::classes::by_name("KtAnnotationUseSiteTarget") {
        t.add(Row {
            owner: Owner::Class(ClassRef::Psi(use_site)),
            ..row(HostClass::AnnotationUseSiteTarget, "getAnnotationUseSiteTarget", Method, psi_get_use_site_target, 0, true, "KtAnnotationUseSiteTarget.getAnnotationUseSiteTarget()")
        });
    }
    t.add(row(HostClass::AnnotationUseSiteTarget, "renderName", Property, use_site_render_name, 0, true, "AnnotationUseSiteTarget.renderName"));
    // The structure lines print every element's range.
    t.add(row(HostClass::TextRange, "startOffset", Property, range_member, 0, true, "UTF-16"));
    t.add(row(HostClass::TextRange, "endOffset", Property, range_member, 1, true, "UTF-16"));
    t.add(row(HostClass::TextRange, "length", Property, range_member, 2, true, "UTF-16 units"));
    t.add(row(HostClass::TextRange, "isEmpty", Method, range_member, 3, true, "start == end (TextRange.isEmpty: !(start < end), the platform's bytecode)"));
    // The dump's `textRange.contains` / `textRange.containsRange` on every element.
    t.add(Row { arity: Arity::exactly(1), ..row(HostClass::TextRange, "contains", Method, range_contains, 0, true, "contains(Int): start <= offset < end; contains(TextRange): start <= range.start && range.end <= end") });
}
