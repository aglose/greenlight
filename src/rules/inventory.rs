//! Every rule of the original tools that greenlight has no port for at all (not even a stub), with
//! the reason: generated from the tools' own inventories (detekt 2.0.0-alpha.7, lint 9.6). These
//! are the deep tier: run the original tool for them and import its report (`[import]`).

use crate::rules::Origin;

/// (origin, rule set or category, id, on by default, why greenlight does not run it).
pub static NOT_PORTED: &[(Origin, &str, &str, bool, &str)] = &[
    // One finding per package, at the first jar on the runtime classpath whose classes use it: a path in
    // the Gradle cache, or a jar of the project's own with the machine's path of it in the message.
    (Origin::Lint, "Correctness", "InvalidPackage", false, "reported at a jar, not at a source file: in the Gradle cache, or a local jar whose message names its absolute path"),
    // See docs/KNOWN-GAPS.md for what lint was measured to report.
    (Origin::Lint, "Security", "TrulyRandom", true, "one finding per module with a minSdk of 18 or less, at the first call in the order of its compiled classes, generated and Java ones included"),
];

#[cfg(test)]
mod tests {
    use super::NOT_PORTED;
    use crate::rules::{detekt, lint, Origin};
    use std::collections::{BTreeSet, HashSet};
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
        // Each family with the macro its list is in, and what every one of its rules' files has, and
        // no other file.
        for (family, list, mark) in [
            ("detekt", "rules!", "pub const IMPLEMENTED: bool"),
            ("lint", "checks!", "pub const IMPLEMENTED: bool"),
            ("ktlint", "ported!", "impl KtRule for Rule"),
            ("own", "own_rules!", "pub static REMEDY: Remedy"),
        ] {
            let dir = rules.join(family);
            let text = std::fs::read_to_string(dir.join("mod.rs")).unwrap();
            let (_, list) = text.split_once(&format!("\n{list} {{\n")).unwrap();
            let (list, _) = list.split_once("\n}\n").unwrap();
            let mut listed = BTreeSet::new();
            // `own` lists its rules by set, which is a directory.
            let mut set = PathBuf::new();
            for line in list.lines().map(|l| l.split("//").next().unwrap().trim()) {
                match line.strip_suffix(" {") {
                    Some(name) => set = PathBuf::from(name),
                    None if line == "}" => set = PathBuf::new(),
                    None => listed.extend(line.split(',').map(str::trim).filter(|n| !n.is_empty()).map(|n| set.join(n))),
                }
            }
            let mut all = Vec::new();
            files(&dir, &mut all);
            let is_rule = |f: &&PathBuf| std::fs::read_to_string(f).unwrap().contains(mark);
            let module = |f: &PathBuf| {
                let f = if f.ends_with("mod.rs") { f.parent().unwrap() } else { f };
                f.strip_prefix(&dir).unwrap().with_extension("")
            };
            let found: BTreeSet<PathBuf> = all.iter().filter(is_rule).map(module).collect();
            let left_out: Vec<_> = found.difference(&listed).collect();
            assert!(left_out.is_empty(), "not in the list of src/rules/{family}/mod.rs, so never run: {left_out:?}");
            // Without this the check above could pass by finding no rules.
            let unmarked: Vec<_> = listed.difference(&found).collect();
            assert!(unmarked.is_empty(), "src/rules/{family}: the files of these rules do not have {mark:?}: {unmarked:?}");
        }
    }

    /// Guard against documentation rule-count drift: `README.md`, `docs/OWN-RULES.md`, and
    /// `docs/PLAN.md` must stay in sync with the live rule inventories.
    #[test]
    fn docs_rule_counts_match_live_inventory() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let lint_ported = lint::known().into_iter().filter(|(_, imp)| *imp).count();
        let detekt_standalone = detekt::known().into_iter().filter(|(m, imp)| *imp && m.set != "ktlint").count();
        let ktlint_ported = crate::rules::ktlint::known().into_iter().filter(|(_, imp)| *imp).count();
        let own_rules = crate::rules::own::known();
        let own_ported = own_rules.len();
        let unported_total = lint::unported().len() + NOT_PORTED.len();
        let total_ported = lint_ported + detekt_standalone + ktlint_ported + own_ported;

        let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
        let expected_own = format!("({own_ported} rules; the list is in [docs/OWN-RULES.md]");
        assert!(readme.contains(&expected_own), "README.md own-rules count drifted; expected `{expected_own}`");

        let plan = std::fs::read_to_string(root.join("docs/PLAN.md")).unwrap();
        let expected_unported = format!("`greenlight rules --unported`, {unported_total} entries");
        assert!(plan.contains(&expected_unported), "docs/PLAN.md unported count drifted; expected `{expected_unported}`");
        let fmt_num = |n: usize| {
            let s = n.to_string();
            if s.len() > 3 { format!("{},{}", &s[..s.len() - 3], &s[s.len() - 3..]) } else { s }
        };
        let expected_ported = format!("{} rules are ported: {lint_ported} lint, {detekt_standalone} detekt, {ktlint_ported} ktlint, {own_ported} greenlight", fmt_num(total_ported));
        assert!(plan.contains(&expected_ported), "docs/PLAN.md ported counts drifted; expected `{expected_ported}`");

        let own_doc = std::fs::read_to_string(root.join("docs/OWN-RULES.md")).unwrap();
        for (m, _) in &own_rules {
            let needle = format!("`{}`", m.id);
            assert!(own_doc.contains(&needle), "docs/OWN-RULES.md is missing own rule `{}`", m.id);
        }
    }
}
