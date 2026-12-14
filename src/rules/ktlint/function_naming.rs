//! `standard:function-naming` (`FunctionNamingRule`): a function name starts with a lower-case
//! letter and is camel case, except factory methods (named after the type they return), overrides,
//! functions annotated with one of `ktlint_function_naming_ignore_when_annotated_with`, and, in a
//! file that imports a test library, backticked names and names with underscores.

use super::naming_util::*;
use crate::rules::prelude::*;
use std::sync::OnceLock;

pub struct Rule;

impl Rule {
    pub fn new() -> Rule {
        Rule
    }
}

fn regexes() -> &'static [Regex; 2] {
    static R: OnceLock<[Regex; 2]> = OnceLock::new();
    R.get_or_init(|| [ktlint_regex("[a-z][A-Za-z\\d]*"), ktlint_regex("(`.*`)|([a-z][A-Za-z\\d_]*)")])
}

const TEST_LIBRARIES: &[&str] = &["io.kotest", "junit.framework", "kotlin.test", "org.junit", "org.testng"];

/// `KtFunction.getName`: the name without backticks.
fn unquoted(name: &str) -> &str {
    if name.len() >= 2 && name.starts_with('`') && name.ends_with('`') {
        &name[1..name.len() - 1]
    } else {
        name
    }
}

/// `isFactoryMethod`: the name is the declared return type's (its user type's last name, as
/// written), or with an expression body that is a call, the called name.
fn is_factory_method(f: &KtFile, n: u32, name: &str) -> bool {
    let tree = f.tree;
    let name = unquoted(name);
    // The return type: a type reference after the value parameters.
    let params = tree.child(n, K::ValueParameterList);
    let ret = params.and_then(|p| tree.children(n).skip_while(|&c| c != p).find(|&c| tree.k(c) == K::TypeReference));
    if let Some(ty) = ret {
        let r = tree.child(ty, K::UserType).and_then(|ut| tree.child(ut, K::NameRef));
        return r.is_some_and(|r| f.text_str(r) == name);
    }
    // The body expression: the last child, when it is not a block.
    let Some(body) = tree.last_child(n) else { return false };
    if tree.k(body) != K::Call || Some(body) == params {
        return false;
    }
    tree.child(body, K::NameRef).is_some_and(|r| f.text_str(r) == name)
}

/// The annotation entries of a modifier list, those inside `@[…]` included: their short names.
fn annotated_with_any(f: &KtFile, n: u32, names: &[Box<str>]) -> bool {
    if names.is_empty() {
        return false;
    }
    let tree = f.tree;
    let Some(list) = tree.child(n, K::ModifierList) else { return false };
    let entry_name = |e: u32| {
        tree.child(e, K::TypeReference)
            .and_then(|ty| tree.child(ty, K::UserType))
            .and_then(|ut| tree.child(ut, K::NameRef))
            .map(|r| f.text_str(r))
    };
    tree.children(list).any(|c| match tree.k(c) {
        K::AnnotationEntry => entry_name(c).is_some_and(|x| names.iter().any(|s| s.as_ref() == x)),
        K::Annotation => tree
            .children(c)
            .any(|e| tree.k(e) == K::AnnotationEntry && entry_name(e).is_some_and(|x| names.iter().any(|s| s.as_ref() == x))),
        _ => false,
    })
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        crate::ktlint_meta!("standard:function-naming")
    }

    fn kinds(&self) -> &'static [K] {
        &[K::Fun]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        let Some((off, name)) = identifier(f, n) else { return };
        if regexes()[0].matches(name) || is_keyword_between_backticks(name) {
            return;
        }
        if f.has_modifier(n, Soft::Override) || is_factory_method(f, n, name) {
            return;
        }
        // `ktlint_function_naming_ignore_when_annotated_with`: pre-parsed once per `.editorconfig`.
        let ec = super::props(out);
        if annotated_with_any(f, n, ec.fn_naming_ignore_anns()) {
            return;
        }
        if regexes()[1].matches(name) && TEST_LIBRARIES.iter().any(|l| imports_from(f, l)) {
            return;
        }
        out.ktlint(off, "Function name should start with a lowercase letter (except factory methods) and use camel case");
    }
}
