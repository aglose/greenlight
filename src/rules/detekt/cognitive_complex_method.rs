//! detekt `CognitiveComplexMethod` (complexity).
//!
//! detekt source: detekt-rules-complexity/src/main/kotlin/dev/detekt/rules/complexity/CognitiveComplexMethod.kt
//! Default options: {"allowedComplexity": 15}

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "CognitiveComplexMethod",
    origin: Origin::Detekt,
    set: "complexity",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub struct Rule {
    allowed_complexity: i64,
    alpha5: bool,
}

impl Default for Rule {
    fn default() -> Rule {
        let mut r = Rule { allowed_complexity: 15, alpha5: false };
        r.configure(&RuleConfig::empty());
        r
    }
}

/// The nesting level detekt's visitor is at when it reaches `n` inside `fun`: one for each
/// enclosing `when`, loop, `catch`, `if` branch, lambda and function below `fun`. An `else`
/// branch that is just another `if` (`else if`) does not nest.
fn nesting(f: &KtFile, fun: u32, n: u32) -> i64 {
    let tree = f.tree;
    let mut level = 0;
    let mut cur = tree.parent_of(n);
    while let Some(a) = cur {
        if a <= fun {
            break;
        }
        match tree.k(a) {
            K::When | K::For | K::While | K::DoWhile | K::Catch | K::Then | K::Fun | K::Lambda => level += 1,
            K::Else if tree.first_child(a).map_or(true, |e| tree.k(e) != K::If) => level += 1,
            _ => {}
        }
        cur = tree.parent_of(a);
    }
    level
}

/// The name a call names, without backticks (`getCallNameExpression()?.getReferencedName()`):
/// none when the callee is not a simple name.
fn call_name<'a>(f: &KtFile<'a>, call: u32) -> Option<&'a [u8]> {
    let t = callee_name(f, call)?;
    Some(if t.len() >= 2 && t[0] == b'`' { &t[1..t.len() - 1] } else { t })
}

/// detekt's `KtCallExpression.isRecursion()`.
fn is_recursion(f: &KtFile, fun: u32, call: u32) -> bool {
    let tree = f.tree;
    // Compared as nullable names: in an anonymous function, which has no name, a call whose
    // callee is not a simple name (`f()()`, `(g)(x)`) is the one that "matches".
    if call_name(f, call) != f.name(fun) {
        return false;
    }
    // Unqualified, or on `this`. A call that is itself the receiver (`f(x).y`) has a qualified
    // parent whose receiver is not `this`, so it does not count.
    let same_scope = match tree.parent_of(call) {
        Some(p) if matches!(tree.k(p), K::DotQualified | K::SafeQualified) => tree.first_child(p).map_or(false, |r| tree.k(r) == K::This),
        _ => true,
    };
    if !same_scope {
        return false;
    }
    // `lambdaArguments.size + valueArguments.size`: `valueArguments` already has the trailing
    // lambdas in it, so each of them counts twice.
    let mut args = 0;
    for c in tree.children(call) {
        match tree.k(c) {
            K::ValueArgumentList => args += tree.children(c).filter(|&a| tree.k(a) == K::ValueArgument).count(),
            K::LambdaArgument => args += 2,
            _ => {}
        }
    }
    args == value_params(f, fun).count()
}

/// The `&&`/`||` sequences of a binary expression and everything in it, as detekt's
/// `calculateBinaryExprComplexity` counts them: the operators in source order, one for the
/// first, and one for each that differs from the one before it or whose expression is directly
/// inside parentheses.
fn logical_sequences(f: &KtFile, binary: u32) -> i64 {
    let tree = f.tree;
    let mut complexity = 0;
    let mut last = T::Eof;
    // Operators are leaves, so in the tree's order they are in source order.
    for d in tree.descendants(binary) {
        if tree.k(d) != K::OperationRef {
            continue;
        }
        let op = f.first_tok(d).kind;
        if !matches!(op, T::AndAnd | T::OrOr) {
            continue;
        }
        let Some(expr) = tree.parent_of(d) else { continue };
        if tree.k(expr) != K::Binary {
            continue;
        }
        let enclosed = tree.parent_of(expr).map_or(false, |p| tree.k(p) == K::Parenthesized);
        if last == T::Eof || last != op || enclosed {
            complexity += 1;
        }
        last = op;
    }
    complexity
}

/// detekt's `CognitiveComplexity.calculate(function)`.
fn cognitive_complexity(f: &KtFile, fun: u32, skip_object_literal_funs: bool) -> i64 {
    let tree = f.tree;
    let mut complexity: i64 = 0;
    // In alpha.6+, a function inside an object literal is not looked into. The test is "has an
    // object literal above it, anywhere", so when the function being measured is itself in one,
    // none of its local functions count. In alpha.5, object literal functions were counted.
    let in_object = skip_object_literal_funs && tree.ancestor(fun, &[K::ObjectLiteral]).is_some();
    let end = tree.end[fun as usize];
    // One past the last node of the object literal being walked through, if any.
    let mut object_end = 0u32;
    // One past the last node of the outermost binary expression being walked through.
    let mut binary_end = 0u32;
    let mut i = fun + 1;
    while i < end {
        match tree.k(i) {
            K::ObjectLiteral if skip_object_literal_funs => object_end = object_end.max(tree.end[i as usize]),
            K::Fun => {
                if in_object || i < object_end {
                    i = tree.end[i as usize];
                    continue;
                }
            }
            K::When | K::For | K::While | K::DoWhile | K::Catch => complexity += 1 + nesting(f, fun, i),
            // An `if` counts at its `then` branch, with the nesting; an `else if` counts 1.
            K::Then => {
                let else_if = tree.parent_of(i).and_then(|iff| tree.parent_of(iff)).map_or(false, |p| tree.k(p) == K::Else);
                complexity += if else_if { 1 } else { 1 + nesting(f, fun, i) };
            }
            // An `else` counts 1, unless it is an `else if`, which its `if` accounts for.
            K::Else => {
                if tree.first_child(i).map_or(true, |e| tree.k(e) != K::If) {
                    complexity += 1;
                }
            }
            K::Break | K::Continue | K::Return => {
                if tree.first_child(i).map_or(false, |c| tree.k(c) == K::LabelQualifier) {
                    complexity += 1;
                }
            }
            K::Call => {
                if is_recursion(f, fun, i) {
                    complexity += 1;
                }
            }
            // The first binary expression reached (an assignment, a comparison, anything) takes
            // every `&&` and `||` below it, however deep: in lambdas, and even in the functions
            // of object literals that are otherwise skipped. Binary expressions inside it are
            // then not looked at again.
            K::Binary => {
                if i >= binary_end {
                    binary_end = tree.end[i as usize];
                    complexity += logical_sequences(f, i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    complexity
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.allowed_complexity = cfg.int("allowedComplexity", 15);
        self.alpha5 = cfg.detekt_version.is_pre_alpha7();
    }

    fn kinds(&self) -> &'static [K] {
        // `KtNamedFunction`: also an anonymous `fun (…) { … }`, not a lambda.
        &[K::Fun]
    }

    fn node(&self, f: &KtFile, n: u32, out: &mut Sink) {
        // The rule's `visitNamedFunction` does not call `super`, so its walk stops at a function
        // and never reaches one declared inside another, at any depth (a local function, a
        // method of a local class or of an object literal in a function body). Those are never
        // reported themselves; they only add to the function around them.
        if f.tree.ancestor(n, &[K::Fun]).is_some() {
            return;
        }
        let complexity = cognitive_complexity(f, n, !self.alpha5);
        if complexity > self.allowed_complexity {
            // `nameAsSafeName`
            let name = f.name(n).map_or("<no name provided>".into(), String::from_utf8_lossy);
            let msg = format!(
                "The function {name} appears to be too complex based on Cognitive Complexity (complexity: {complexity}). Defined maximum allowed complexity for methods is set to '{}'",
                self.allowed_complexity
            );
            // `Entity.atName`: the name, or without one the start of the function.
            match f.name_node(n) {
                Some(_) => out.name(f, n, msg),
                None => out.at(n, psi_start(f, n), msg),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kotlin::KtWorkspace;
    use crate::rules::detekt_versions::DetektVersion;

    #[test]
    fn alpha5_counts_object_literal_methods() {
        let src = "fun outer(a: Boolean) = object {\n    fun inner() {\n        if (a) {\n            if (a) {\n                if (a) {}\n            }\n        }\n    }\n}\n";
        let mut ws = KtWorkspace::default();
        ws.parse(src.as_bytes());
        let f = KtFile::new("A.kt", src.as_bytes(), &ws.lexed, &ws.tree);

        let run = |version: DetektVersion| -> usize {
            let mut rule = Rule::default();
            let node = crate::yaml::parse("allowedComplexity: 1");
            let mut cfg = RuleConfig::for_node(Some(&node));
            cfg.detekt_version = version;
            rule.configure(&cfg);
            let mut sink = Sink::new();
            for n in 0..f.tree.len() {
                if rule.kinds().contains(&f.tree.k(n)) {
                    rule.node(&f, n, &mut sink);
                }
            }
            sink.raw.len()
        };

        assert_eq!(run(DetektVersion::Alpha7), 0);
        assert_eq!(run(DetektVersion::Alpha5), 1);
    }
}
