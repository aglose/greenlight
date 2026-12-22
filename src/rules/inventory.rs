//! Every rule of the original tools that greenlight has no port for at all (not even a stub), with
//! the reason: generated from the tools' own inventories (detekt 2.0.0-alpha.7, lint 9.6). These
//! are the deep tier: run the original tool for them and import its report (`[import]`).

use crate::rules::Origin;

/// (origin, rule set or category, id, on by default, why greenlight does not run it).
pub static NOT_PORTED: &[(Origin, &str, &str, bool, &str)] = &[
    (Origin::Lint, "Correctness", "Aligned16KB", true, "needs bytecode or binary files"),
    (Origin::Lint, "Correctness", "GuardedBy", false, "needs lock-set analysis over resolved Kotlin properties and accessors"),
    (Origin::Lint, "Correctness", "InvalidPackage", false, "ClassScanner on Scope.JAVA_LIBRARY_SCOPE only (reports on external .jar libraries, 0 findings on source files)"),
    (Origin::Lint, "Correctness", "ReflectionAnnotation", false, "needs resolved types or calls"),
    (Origin::Lint, "Security", "TrulyRandom", true, "ClassScanner on Scope.CLASS_FILE_SCOPE only (reports on compiled .class bytecode, 0 findings on source files)"),
];

#[cfg(test)]
mod tests {
    use super::NOT_PORTED;
    use crate::rules::{detekt, lint, Origin};
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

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
                Origin::Custom | Origin::Ktlint | Origin::Greenlight => {}
            }
        }
    }

    /// A rule has a `mod` line and a line in the list that registers it, both in its family's
    /// `mod.rs`. Without the first the list does not compile; without the second the rule would
    /// never run, and nothing else would say so.
    #[test]
    fn every_rule_file_is_in_its_familys_list() {
        fn files(dir: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    files(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let rules = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/rules");
        // Each family with what every one of its rules' files has, and no other file.
        for (family, mark) in [
            ("detekt", "pub const IMPLEMENTED: bool"),
            ("lint", "pub const IMPLEMENTED: bool"),
            ("ktlint", "impl KtRule for Rule"),
            ("own", "pub static REMEDY: Remedy"),
        ] {
            let list = std::fs::read_to_string(rules.join(family).join("mod.rs")).unwrap();
            let listed: HashSet<&str> = list.lines().filter_map(|l| l.trim().strip_suffix(',')).collect();
            let mut all = Vec::new();
            files(&rules.join(family), &mut all);
            let (mut found, mut left_out) = (0, Vec::new());
            for file in all.iter().filter(|f| std::fs::read_to_string(f).unwrap().contains(mark)) {
                found += 1;
                let module = if file.ends_with("mod.rs") { file.parent().unwrap() } else { file };
                if !listed.contains(module.file_stem().unwrap().to_str().unwrap()) {
                    left_out.push(file.strip_prefix(&rules).unwrap().display().to_string());
                }
            }
            assert!(found > 40, "{family}: only {found} rule files found: is {mark:?} still what they have?");
            assert!(left_out.is_empty(), "not in the list of src/rules/{family}/mod.rs, so never run: {left_out:?}");
        }
    }
}
