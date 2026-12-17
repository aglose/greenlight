//! Every rule of the original tools that greenlight has no port for at all (not even a stub), with
//! the reason: generated from the tools' own inventories (detekt 2.0.0-alpha.7, lint 9.6). These
//! are the deep tier: run the original tool for them and import its report (`[import]`).

use crate::rules::Origin;

/// (origin, rule set or category, id, on by default, why greenlight does not run it).
pub static NOT_PORTED: &[(Origin, &str, &str, bool, &str)] = &[
    (Origin::Detekt, "potential-bugs", "Deprecation", false, "needs type resolution (detekt runs it only with a classpath)"),
    (Origin::Lint, "Correctness", "Aligned16KB", true, "needs bytecode or binary files"),
    (Origin::Lint, "Correctness", "GuardedBy", false, "needs lock-set analysis over resolved Kotlin properties and accessors"),
    (Origin::Lint, "Correctness", "InvalidPackage", false, "ClassScanner on Scope.JAVA_LIBRARY_SCOPE only (reports on external .jar libraries, 0 findings on source files)"),
    (Origin::Lint, "Correctness", "MemberExtensionConflict", false, "needs resolved types or calls"),
    (Origin::Lint, "Correctness", "ReflectionAnnotation", false, "needs resolved types or calls"),
    (Origin::Lint, "Lint Implementation Issues", "UElementAsPsi", true, "needs resolved types or calls"),
    (Origin::Lint, "Security", "TrulyRandom", true, "ClassScanner on Scope.CLASS_FILE_SCOPE only (reports on compiled .class bytecode, 0 findings on source files)"),
];

#[cfg(test)]
mod tests {
    use super::NOT_PORTED;
    use crate::rules::{detekt, lint, Origin};
    use std::collections::HashSet;

    #[test]
    fn inventory_has_no_duplicates_or_ported_rules() {
        let mut seen = HashSet::new();
        for &(origin, _, id, _, _) in NOT_PORTED {
            assert!(seen.insert((origin, id)), "duplicate entry in inventory::NOT_PORTED: {origin:?} {id}");
        }
        let detekt_impl: HashSet<&str> = detekt::known().into_iter().filter(|(_, imp)| *imp).map(|(m, _)| m.id).collect();
        let lint_impl: HashSet<&str> = lint::known().into_iter().filter(|(_, imp)| *imp).map(|(m, _)| m.id).collect();
        let lint_unported: HashSet<&str> = lint::unported().into_iter().map(|(id, _)| id).collect();
        for &(origin, _, id, _, _) in NOT_PORTED {
            match origin {
                Origin::Detekt => assert!(!detekt_impl.contains(id), "ported detekt rule still in NOT_PORTED: {id}"),
                Origin::Lint => {
                    assert!(!lint_impl.contains(id), "ported lint check still in NOT_PORTED: {id}");
                    assert!(!lint_unported.contains(id), "lint check double-counted in NOT_PORTED and detector UNPORTED: {id}");
                }
                Origin::Custom | Origin::Ktlint => {}
            }
        }
    }
}
