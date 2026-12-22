//! Questions rules keep asking of the tree, named as the Kotlin compiler's PSI names them, so
//! that a rule ported from detekt or lint reads like its original.

use crate::kotlin::{CommentKind, KtFile, Soft, K, T};

/// `KtProperty.isLocal` (and `KtNamedFunction.isLocal`): declared inside a function body rather
/// than in a file, a class or at the top level of a script. A script's declarations are neither
/// local nor top-level in PSI: they are members of the `KtScript` (`isMember`).
pub fn is_local(f: &KtFile, prop: u32) -> bool {
    !matches!(f.tree.parent_of(prop).map(|p| f.tree.k(p)), Some(K::File) | Some(K::ClassBody) | None) && !is_script_member(f, prop)
}

/// `isTopLevel`: declared directly in the file (in a script, nothing is: see `is_script_member`).
pub fn is_top_level(f: &KtFile, decl: u32) -> bool {
    matches!(f.tree.parent_of(decl).map(|p| f.tree.k(p)), Some(K::File))
}

/// `KtPsiUtil.isScriptDeclaration`: a declaration at the top level of a script, whose parent is
/// the script's block.
pub fn is_script_member(f: &KtFile, decl: u32) -> bool {
    let tree = f.tree;
    match tree.parent_of(decl) {
        Some(b) if tree.k(b) == K::Block => tree.parent_of(b).map_or(false, |s| tree.k(s) == K::Script),
        _ => false,
    }
}

/// A script's `Block` (its statements), if the file is a script parsed as one.
pub fn script_block(f: &KtFile) -> Option<u32> {
    let script = f.tree.children(0).find(|&c| f.tree.k(c) == K::Script)?;
    f.tree.child(script, K::Block)
}

/// The nearest enclosing node of a kind, starting with the node itself
/// (`getNonStrictParentOfType`).
pub fn non_strict_parent(f: &KtFile, n: u32, kind: K) -> Option<u32> {
    let mut cur = Some(n);
    while let Some(c) = cur {
        if f.tree.k(c) == kind {
            return Some(c);
        }
        cur = f.tree.parent_of(c);
    }
    None
}

/// The nearest enclosing node of a kind, not counting the node itself (`getStrictParentOfType`).
pub fn strict_parent(f: &KtFile, n: u32, kind: K) -> Option<u32> {
    f.tree.parent_of(n).and_then(|p| non_strict_parent(f, p, kind))
}

pub fn is_override(f: &KtFile, decl: u32) -> bool {
    f.has_modifier(decl, Soft::Override)
}

/// The parameters of a function, constructor or lambda: the `ValueParameter`s of its list.
pub fn value_params<'a>(f: &'a KtFile, decl: u32) -> impl Iterator<Item = u32> + 'a {
    let list = f.tree.child(decl, K::ValueParameterList);
    let it = list.map(|l| f.tree.children(l));
    it.into_iter().flatten().filter(move |&c| f.tree.k(c) == K::ValueParameter)
}

/// A function's receiver type: the `TypeReference` that comes before its name.
pub fn receiver_type(f: &KtFile, fun: u32) -> Option<u32> {
    let name = f.name_node(fun);
    for c in f.tree.children(fun) {
        match f.tree.k(c) {
            K::TypeReference => return if name.map_or(true, |n| c < n) { Some(c) } else { None },
            K::Name | K::ValueParameterList => return None,
            _ => {}
        }
    }
    None
}

/// A function's or accessor's declared return type: the `TypeReference` after its parameters.
pub fn return_type(f: &KtFile, fun: u32) -> Option<u32> {
    let params = f.tree.child(fun, K::ValueParameterList)?;
    f.tree.children(fun).find(|&c| c > params && f.tree.k(c) == K::TypeReference)
}

/// A property's or parameter's declared type: the `TypeReference` after its name.
pub fn declared_type(f: &KtFile, decl: u32) -> Option<u32> {
    let name = f.name_node(decl)?;
    f.tree.children(decl).find(|&c| c > name && f.tree.k(c) == K::TypeReference)
}

/// `bodyBlockExpression`: the `{ … }` body of a function, if it has one.
pub fn body_block(f: &KtFile, fun: u32) -> Option<u32> {
    f.tree.children(fun).find(|&c| f.tree.k(c) == K::Block)
}

/// `bodyExpression`: a function's block, or the expression after its `=`.
pub fn body_expression(f: &KtFile, fun: u32) -> Option<u32> {
    if let Some(b) = body_block(f, fun) {
        return Some(b);
    }
    if f.own_token(fun, T::Eq).is_some() {
        return f.tree.last_child(fun).filter(|&c| is_expression(f.tree.k(c)));
    }
    None
}

/// The value a variable of `val (a, b) = value` takes its part of; none for those of a lambda's
/// parameter or a loop.
pub fn destructured(f: &KtFile, entry: u32) -> Option<u32> {
    f.tree.parent_of(entry).filter(|&d| f.tree.k(d) == K::DestructuringDeclaration).and_then(|d| f.tree.last_child(d)).filter(|&v| is_expression(f.tree.k(v)))
}

/// A property's initializer: the expression after its `=`.
pub fn initializer(f: &KtFile, prop: u32) -> Option<u32> {
    let eq = f.own_token(prop, T::Eq)?;
    f.tree.children(prop).find(|&c| f.tree.tok_start[c as usize] > eq && is_expression(f.tree.k(c)))
}

/// Whether a node kind is an expression (a `KtExpression` that can be evaluated), as opposed to
/// a wrapper such as `Then`, `ValueArgument` or a string template entry.
pub fn is_expression(k: K) -> bool {
    matches!(
        k,
        K::Block
            | K::If
            | K::When
            | K::For
            | K::While
            | K::DoWhile
            | K::Try
            | K::Return
            | K::Throw
            | K::Break
            | K::Continue
            | K::Binary
            | K::BinaryWithType
            | K::IsExpr
            | K::Prefix
            | K::Postfix
            | K::Call
            | K::DotQualified
            | K::SafeQualified
            | K::ArrayAccess
            | K::Lambda
            | K::Parenthesized
            | K::StringTemplate
            | K::IntConst
            | K::FloatConst
            | K::BoolConst
            | K::CharConst
            | K::Null
            | K::NameRef
            | K::This
            | K::Super
            | K::ObjectLiteral
            | K::CallableRef
            | K::ClassLiteral
            | K::Labeled
            | K::Annotated
            | K::CollectionLiteral
            | K::Fun
    )
}

/// The number of children the compiler's tree would have for this node
/// (`PsiElement.children.size`): greenlight's `Name` nodes are leaves there, so they don't count; a
/// doc comment is an element there, so one bound to a child declaration is inside that child and
/// a free-standing one counts (see [`free_kdocs`]).
pub fn psi_child_count(f: &KtFile, n: u32) -> usize {
    f.tree.children(n).filter(|&c| f.tree.k(c) != K::Name).count() + free_kdocs(f, n).count()
}

/// Whether a node is a `KtCallElement`: something that takes value arguments.
pub fn is_call_element(k: K) -> bool {
    matches!(k, K::Call | K::AnnotationEntry | K::SuperTypeCallEntry | K::ConstructorDelegationCall | K::EnumEntry)
}

/// Whether a `Class` node is an interface (rather than a class).
pub fn is_interface(f: &KtFile, class: u32) -> bool {
    f.own_token(class, T::Interface).is_some()
}

pub fn is_enum(f: &KtFile, class: u32) -> bool {
    f.has_modifier(class, Soft::Enum)
}

pub fn is_companion(f: &KtFile, object: u32) -> bool {
    f.has_modifier(object, Soft::Companion)
}

/// The declarations in a class's or object's body.
pub fn members<'a>(f: &'a KtFile, class: u32) -> impl Iterator<Item = u32> + 'a {
    let body = f.tree.child(class, K::ClassBody);
    body.map(|b| f.tree.children(b)).into_iter().flatten()
}

/// The statements of a block.
pub fn statements<'a>(f: &'a KtFile, block: u32) -> impl Iterator<Item = u32> + 'a {
    f.tree.children(block)
}

/// The callee of a call as a simple name: `foo` in `foo(…)` and in `a.foo(…)`'s selector.
pub fn callee_name<'a>(f: &KtFile<'a>, call: u32) -> Option<&'a [u8]> {
    let c = f.tree.first_child(call)?;
    if f.tree.k(c) == K::NameRef {
        Some(f.text(c))
    } else {
        None
    }
}

/// The value arguments of a call, in order (not its trailing lambdas).
pub fn value_args<'a>(f: &'a KtFile, call: u32) -> impl Iterator<Item = u32> + 'a {
    let list = f.tree.child(call, K::ValueArgumentList);
    list.map(|l| f.tree.children(l)).into_iter().flatten().filter(move |&c| f.tree.k(c) == K::ValueArgument)
}

/// The expression of a value argument (after any `name =` and `*`).
pub fn arg_expression(f: &KtFile, arg: u32) -> Option<u32> {
    f.tree.children(arg).find(|&c| f.tree.k(c) != K::ValueArgumentName)
}

pub fn is_named_arg(f: &KtFile, arg: u32) -> bool {
    f.tree.child(arg, K::ValueArgumentName).is_some()
}

/// The receiver and selector of `a.b` or `a?.b`.
pub fn qualified_parts(f: &KtFile, n: u32) -> Option<(u32, u32)> {
    let mut kids = f.tree.children(n);
    let a = kids.next()?;
    let b = kids.next()?;
    Some((a, b))
}

/// Strip parentheses, labels and annotations from around an expression (`KtPsiUtil.deparenthesize`).
pub fn deparenthesize(f: &KtFile, mut n: u32) -> u32 {
    loop {
        match f.tree.k(n) {
            K::Parenthesized | K::Labeled | K::Annotated => match f.tree.last_child(n) {
                Some(c) => n = c,
                None => return n,
            },
            _ => return n,
        }
    }
}

// --- Comments and the declarations they belong to ---------------------------------------------
//
// Comments are not in greenlight's tree; in the compiler's they are leaves, and its parser decides
// which element each lies in with its edge binders (`closeDeclarationWithCommentBinders`): a
// declaration takes the comments before it (`PrecedingCommentsBinder`, or for parameters and local
// variables `PrecedingDocCommentsBinder`) and the plain comments after it on its last line
// (`TrailingCommentsBinder`). Every other element starts at its first token and ends at its last.

/// Which comments before it the compiler's parser makes part of a node.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Binds {
    /// None: the node starts at its first token.
    Nothing,
    /// The nearest doc comment, and what lies between it and the node (`PrecedingDocCommentsBinder`).
    Doc,
    /// That, or else the plain comments directly above (`PrecedingCommentsBinder`).
    Plain,
}

/// The binder the compiler's parser gives a node. Declarations at the top level, in a class body
/// and in a block, enum entries, property accessors and `companion { }` blocks take plain
/// comments; a property or destructuring declaration in a block (local, or at a script's top
/// level), a `when` subject variable, and the parameters of functions, constructors, `catch`
/// clauses, function types and context lists take doc comments only; the parameters of a lambda,
/// a `for` or a setter, a primary constructor, type parameters and an object literal's object
/// take nothing.
pub fn comment_binder(f: &KtFile, n: u32) -> Binds {
    let tree = f.tree;
    let parent = tree.parent_of(n).map(|p| tree.k(p));
    match tree.k(n) {
        K::Fun | K::Class | K::TypeAlias | K::SecondaryConstructor | K::ClassInitializer | K::EnumEntry | K::PropertyAccessor | K::CompanionBlock => {
            Binds::Plain
        }
        K::ObjectDeclaration if parent != Some(K::ObjectLiteral) => Binds::Plain,
        K::Property | K::DestructuringDeclaration if matches!(parent, Some(K::File) | Some(K::ClassBody)) => Binds::Plain,
        K::Property => Binds::Doc,
        K::DestructuringDeclaration if !matches!(parent, Some(K::ValueParameter) | Some(K::For)) => Binds::Doc,
        K::ValueParameter if parent == Some(K::ContextReceiverList) => Binds::Doc,
        K::ValueParameter if parent == Some(K::ValueParameterList) => {
            let owner = tree.parent_of(n).and_then(|l| tree.parent_of(l)).map(|o| tree.k(o));
            if matches!(owner, Some(K::FunctionLiteral) | Some(K::PropertyAccessor)) {
                Binds::Nothing
            } else {
                Binds::Doc
            }
        }
        _ => Binds::Nothing,
    }
}

/// The innermost node that has token `t` among its tokens.
pub fn innermost_at(f: &KtFile, t: u32) -> u32 {
    let tree = f.tree;
    let mut n = (tree.tok_start.partition_point(|&s| s <= t) as u32).saturating_sub(1);
    while tree.tok_end[n as usize] <= t {
        match tree.parent_of(n) {
            Some(p) => n = p,
            None => return n,
        }
    }
    n
}

/// Whether `n` is a brace-less `if` without an `else` (`if (c) stmt // comment`): in Kotlin PSI,
/// such an `if` keeps a plain trailing comment on its last line.
fn is_braceless_if_without_else(f: &KtFile, n: u32) -> bool {
    let tree = f.tree;
    if tree.k(n) != K::If || tree.child(n, K::Else).is_some() {
        return false;
    }
    tree.child(n, K::Then).and_then(|t| tree.first_child(t)).is_some_and(|b| tree.k(b) != K::Block)
}

/// The innermost declaration that ends with token `t` and takes the comments trailing it
/// (`TrailingCommentsBinder`, which every declaration with a preceding binder has, an import
/// directive, and a brace-less `if` without `else`).
pub fn trailing_binder_at(f: &KtFile, t: u32) -> Option<u32> {
    let tree = f.tree;
    if tree.len() == 0 {
        return None;
    }
    let mut n = innermost_at(f, t);
    while tree.tok_end[n as usize] == t + 1 {
        if tree.k(n) == K::ImportDirective || comment_binder(f, n) != Binds::Nothing || is_braceless_if_without_else(f, n) {
            return Some(n);
        }
        n = tree.parent_of(n)?;
    }
    None
}

/// Where the comments end that `TrailingCommentsBinder` gives the declaration ending at offset
/// `from`: the plain comments after it on its line (a doc comment or a line break stops it).
pub fn trailing_end(f: &KtFile, from: u32, limit: u32) -> u32 {
    let comments = &f.lexed.comments;
    let mut end = from;
    for c in &comments[comments.partition_point(|c| c.start < from)..] {
        if c.start >= limit || c.kind == CommentKind::KDoc || f.src[end as usize..c.start as usize].contains(&b'\n') {
            break;
        }
        end = c.end;
    }
    end
}

/// Where the compiler's tree says a node starts: at the comments its parser binds to it, if any
/// (`Entity.from(declaration)` reports there).
///
/// The comments on offer are those between the node and the token before it, less the ones
/// trailing a declaration that ends there. The nearest doc comment among them is bound, with
/// everything after it. Failing that, and for a node that takes plain comments, a comment is bound
/// if a line break comes before it or it sits right against the code before it, and then so is
/// everything after it; a blank line ends the search. Nothing at all is on offer when an
/// enclosing element starts at the same token (a function that is a call's argument, say): that
/// element's edge is placed first and takes no comments; nor when an empty element (an empty
/// branch) sits at that token, as in `if (a)⏎ /** doc */ fun f() {}`. An empty error element does
/// not count: the compiler ties it to the code before it (`val a = 1 /** doc */ val b = 2`). A lambda's body is
/// the exception: it takes every comment before its first statement, and the statement may then
/// bind them. See [`comment_binder`] for which nodes take which comments.
pub fn psi_start(f: &KtFile, n: u32) -> u32 {
    let tree = f.tree;
    let first = f.span(n).0;
    let binds = comment_binder(f, n);
    if binds == Binds::Nothing {
        return first;
    }
    let t = tree.tok_start[n as usize];
    // The file's text starts after a byte-order mark: a comment right there sits against the start.
    let bom = if f.src.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
    let prev_end = if t == 0 { bom } else { f.tok(t - 1).end };
    let comments = &f.lexed.comments;
    let hi = comments.partition_point(|c| c.start < first);
    if hi == 0 || comments[hi - 1].start < prev_end {
        return first;
    }
    // An empty node at this token, before this one (the last of the nodes that end here).
    let mut i = n;
    while i > 0 {
        i -= 1;
        let (s, e) = (tree.tok_start[i as usize], tree.tok_end[i as usize]);
        if e != t || s > t {
            if e < t {
                break;
            }
            continue;
        }
        // (An empty error element is tied to the left, `PsiBuilderImpl.error`: it sits against
        // the code before it, and the comments after it are still on offer.)
        if s == t && tree.k(i) != K::Error {
            return first;
        }
    }
    let mut from = prev_end;
    match tree.parent_of(n) {
        // (A script's block starts after the import list, before any comment, like the file.)
        Some(p)
            if tree.tok_start[p as usize] == t
                && tree.k(p) != K::File
                && !(tree.k(p) == K::Block && tree.parent_of(p).map(|g| tree.k(g)) == Some(K::Script)) =>
        {
            if tree.k(p) != K::Block || tree.parent_of(p).map(|g| tree.k(g)) != Some(K::FunctionLiteral) {
                return first;
            }
            // The lambda's body begins at the first comment; that comment is then the first thing
            // on offer, as if it sat right against the code before it.
            from = comments[comments[..hi].partition_point(|c| c.start < prev_end)].start;
        }
        _ => {
            if t > 0 && trailing_binder_at(f, t - 1).is_some() {
                from = trailing_end(f, prev_end, first);
            }
        }
    }
    let mut lo = comments[..hi].partition_point(|c| c.start < from);
    // A shebang line is a child of the file in PSI, never bound to a declaration (the empty
    // package directive's `BindFirstShebangWithWhitespaceOnly` keeps it out).
    if lo < hi && comments[lo].kind == CommentKind::Shebang {
        lo += 1;
        from = comments[lo - 1].end;
    }
    let between = &comments[lo..hi];
    if let Some(doc) = between.iter().rev().find(|c| c.kind == CommentKind::KDoc) {
        return doc.start;
    }
    if binds != Binds::Plain {
        return first;
    }
    let mut start = first;
    let mut next = first;
    for (i, c) in between.iter().enumerate().rev() {
        if f.src[c.end as usize..next as usize].iter().filter(|&&b| b == b'\n').count() > 1 {
            break;
        }
        let before = &f.src[if i == 0 { from } else { between[i - 1].end } as usize..c.start as usize];
        if (i == 0 && before.is_empty()) || before.contains(&b'\n') {
            start = c.start;
        }
        next = c.start;
    }
    start
}

/// The doc comment the compiler binds to a declaration (its `docComment`, the KDoc that is the
/// declaration's first child in PSI), as an index into `f.lexed.comments`.
pub fn psi_kdoc(f: &KtFile, decl: u32) -> Option<usize> {
    let start = psi_start(f, decl);
    if start == f.span(decl).0 {
        return None;
    }
    let comments = &f.lexed.comments;
    let i = comments.partition_point(|c| c.start < start);
    // The bound comments run from `start` to the declaration; the doc comment, if one is bound,
    // is the first of them (a binder takes the nearest doc comment and what follows it).
    (i < comments.len() && comments[i].start == start && comments[i].kind == CommentKind::KDoc).then_some(i)
}

/// `KtDeclaration.docComment` (`findDocComment`): the first doc comment that is a direct child of
/// the declaration or of its modifier list, as an index into `f.lexed.comments`. That is the one
/// bound in front of it ([`psi_kdoc`]), or failing that one written inside its header, between
/// its parts (`@Ann /** doc */ fun f()`), that no part of it has bound.
pub fn doc_comment(f: &KtFile, decl: u32) -> Option<usize> {
    if let Some(d) = psi_kdoc(f, decl) {
        return Some(d);
    }
    let comments = &f.lexed.comments;
    let (start, end) = f.span(decl);
    let mut i = comments.partition_point(|c| c.start < start);
    if i >= comments.len() || comments[i].start >= end {
        return None;
    }
    kdoc_among_children(f, decl, &mut i, end, true)
}

/// The first doc comment from comment `*i` on that lies between the children of `node`, before
/// `end`, and is not bound to the child after it.
fn kdoc_among_children(f: &KtFile, node: u32, i: &mut usize, end: u32, into_modifiers: bool) -> Option<usize> {
    let comments = &f.lexed.comments;
    for c in f.tree.children(node) {
        let (cs, ce) = f.span(c);
        let mut bound_from = None;
        while *i < comments.len() && comments[*i].start < cs {
            if comments[*i].kind == CommentKind::KDoc {
                let from = *bound_from.get_or_insert_with(|| psi_start(f, c));
                if comments[*i].start < from {
                    return Some(*i);
                }
            }
            *i += 1;
        }
        if *i >= comments.len() || comments[*i].start >= end {
            return None;
        }
        if into_modifiers && f.tree.k(c) == K::ModifierList {
            if let Some(d) = kdoc_among_children(f, c, i, ce, false) {
                return Some(d);
            }
        }
        *i += comments[*i..].partition_point(|x| x.start < ce);
        if *i >= comments.len() || comments[*i].start >= end {
            return None;
        }
    }
    while *i < comments.len() && comments[*i].start < end {
        if comments[*i].kind == CommentKind::KDoc {
            return Some(*i);
        }
        *i += 1;
    }
    None
}

/// Whether the doc comment `c` (an index into `f.lexed.comments`) is bound to a declaration, or a
/// free-standing `KDoc` element in PSI.
pub fn kdoc_owner(f: &KtFile, c: usize) -> Option<u32> {
    let tree = f.tree;
    let comment = f.lexed.comments[c];
    // The nodes that start at the next token, outermost first: only those can have it bound.
    let next = f.toks().partition_point(|t| t.start < comment.end) as u32;
    let mut n = tree.tok_start.partition_point(|&s| s < next) as u32;
    while n < tree.len() && tree.tok_start[n as usize] == next {
        if tree.tok_end[n as usize] > next && psi_start(f, n) <= comment.start {
            return Some(n);
        }
        n += 1;
    }
    None
}

/// The node a free-standing doc comment is a child of in PSI: the innermost node holding the
/// tokens on both sides of it (the file, a block, a class body, …).
fn kdoc_parent(f: &KtFile, c: usize) -> u32 {
    let tree = f.tree;
    let comment = f.lexed.comments[c];
    let next = f.toks().partition_point(|t| t.start < comment.end) as u32;
    if next == 0 {
        return 0;
    }
    let mut n = innermost_at(f, next - 1);
    while tree.tok_end[n as usize] <= next {
        match tree.parent_of(n) {
            Some(p) => n = p,
            None => break,
        }
    }
    n
}

/// The doc comments that are PSI children of `n` without being bound to a declaration (a KDoc is a
/// composite element, so it counts among `PsiElement.children`; plain comments are leaves and do
/// not), as indices into `f.lexed.comments`.
pub fn free_kdocs<'a>(f: &'a KtFile, n: u32) -> impl Iterator<Item = usize> + 'a {
    let (start, end) = f.span(n);
    let comments = &f.lexed.comments;
    let lo = comments.partition_point(|c| c.end <= start);
    let hi = comments.partition_point(|c| c.start < end);
    (lo..hi).filter(move |&c| comments[c].kind == CommentKind::KDoc && kdoc_parent(f, c) == n && kdoc_owner(f, c).is_none())
}

/// The number of a node's lines, first to last inclusive.
pub fn line_span(f: &KtFile, n: u32) -> u32 {
    f.end_line(n) - f.start_line(n) + 1
}

/// The text of a string template if it is a plain literal (no `$` templates), without quotes.
///
/// (A raw string has a literal entry per line and per line break, as in PSI; a plain string's
/// text is all of them.)
pub fn plain_string<'a>(f: &KtFile<'a>, s: u32) -> Option<&'a [u8]> {
    if f.tree.k(s) != K::StringTemplate {
        return None;
    }
    let (mut first, mut last) = (None, 0);
    for c in f.tree.children(s) {
        if f.tree.k(c) != K::LiteralStringEntry {
            return None;
        }
        first.get_or_insert(c);
        last = c;
    }
    match first {
        None => Some(b""),
        Some(a) => Some(&f.src[f.span(a).0 as usize..f.span(last).1 as usize]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kotlin::KtWorkspace;

    fn with<R>(src: &str, then: impl FnOnce(&KtFile) -> R) -> R {
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("A.kt", src.as_bytes(), &ws.lexed, &ws.tree);
        then(&f)
    }

    fn nodes(f: &KtFile, k: K) -> Vec<u32> {
        (0..f.tree.len()).filter(|&n| f.tree.k(n) == k).collect()
    }

    /// The compiler's tree for this source (`PsiRaw`, detekt 2.0.0-alpha.7's parser): the catch
    /// block holds a KDoc and the throw; `g`'s block a KDoc and the return; `h`'s block only the
    /// property, the KDoc inside it; `i`'s block the call and the trailing KDoc; parameter `a`
    /// has its KDoc, and the plain comment above `b` is the parameter list's.
    const KDOCS: &str = "fun f() { try {} catch (e: IllegalStateException) { /** doc */ throw e } }
fun g() { /** d */ return 1 }
fun h() { /** d */ val x = 1 }
fun i() {
    foo()
    /** trailing */
}
class C(
    /** p */ val a: Int,
    // plain
    val b: Int,
)
";

    #[test]
    fn kdoc_children_count_as_in_psi() {
        with(KDOCS, |f| {
            let blocks = nodes(f, K::Block);
            let counts: Vec<usize> = blocks.iter().map(|&b| psi_child_count(f, b)).collect();
            // try's block, catch's block, f's, g's, h's, i's (in pre-order: f's body first).
            assert_eq!(counts, [1, 0, 2, 2, 1, 2]);
            let params = nodes(f, K::ValueParameter);
            let (a, b) = (params[params.len() - 2], params[params.len() - 1]);
            assert_eq!(psi_start(f, a), KDOCS.find("/** p */").unwrap() as u32);
            assert!(doc_comment(f, a).is_some());
            assert_eq!(psi_start(f, b), f.span(b).0);
            let prop = nodes(f, K::Property)[0];
            assert_eq!(doc_comment(f, prop).map(|c| f.lexed.comments[c].start), Some(KDOCS.find("/** d */ val").unwrap() as u32));
        });
    }

    /// The compiler's tree for this source (`PsiRaw`): the doc comment is a child of the class,
    /// not of the primary constructor (which binds nothing); `// c` is the block's (a local
    /// variable binds only doc comments) and `// d` the local function's.
    #[test]
    fn binders_by_kind() {
        let src = "private class P\n/** Doc. */\ninternal constructor()\n\nfun f() {\n    // c\n    lateinit var a: String\n    // d\n    fun local() {}\n}\n";
        with(src, |f| {
            let ctor = nodes(f, K::PrimaryConstructor)[0];
            let class = nodes(f, K::Class)[0];
            assert_eq!(psi_start(f, ctor), f.span(ctor).0);
            assert_eq!(psi_child_count(f, class), 3);
            assert_eq!(doc_comment(f, class).map(|c| f.lexed.comments[c].start), Some(16));
            let prop = nodes(f, K::Property)[0];
            assert_eq!(psi_start(f, prop), f.span(prop).0);
            let local = nodes(f, K::Fun)[1];
            assert_eq!(psi_start(f, local), src.find("// d").unwrap() as u32);
        });
    }

    /// `if (a)⏎ /** doc */ fun named() {}`: the empty `then` sits at `fun`, so the declaration is
    /// offered no comments (detekt's LongMethod counts the doc comment's lines in the outer
    /// function: tests/fixtures/detekt/LongMethod-adversarial).
    #[test]
    fn an_empty_element_takes_the_gap() {
        let src = "fun f(a: Boolean) {\n    if (a)\n        /** doc */\n        fun named() {}\n}\n";
        with(src, |f| {
            let named = *nodes(f, K::Fun).last().unwrap();
            assert_eq!(psi_start(f, named), f.span(named).0);
        });
    }
}
