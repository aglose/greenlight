//! Self-checks of the own rules' list: ids unique across every origin, sets that cannot be taken
//! for another tool's, and each rule's remediation consistent with its meta.

use super::*;
use crate::rules::{detekt, detekt_versions, inventory, ktlint, lint, Origin};

/// Every id another origin has (ported or not, with its aliases), lowercased.
fn other_ids() -> Vec<(String, &'static str)> {
    let mut v: Vec<(String, &'static str)> = Vec::new();
    let mut add = |id: &str, from: &'static str| v.push((id.to_ascii_lowercase(), from));
    for (m, _) in detekt::known().into_iter().chain(lint::known()).chain(ktlint::known()).chain(detekt::ktlint_wrapper::known()) {
        add(m.id, "a built-in rule");
        for a in m.aliases {
            add(a, "an alias");
        }
    }
    for (id, _, _) in detekt_versions::known_rules() {
        add(id, "detekt");
    }
    for (id, _) in lint::unported() {
        add(id, "lint (not ported)");
    }
    for (_, _, id, _, _) in inventory::NOT_PORTED {
        add(id, "inventory::NOT_PORTED");
    }
    v
}

#[test]
fn ids_are_unique_across_every_origin() {
    let others = other_ids();
    let mut seen = std::collections::HashSet::new();
    for (m, _) in rules() {
        assert_eq!(m.origin, Origin::Greenlight, "{}", m.id);
        assert!(seen.insert(m.id.to_ascii_lowercase()), "{}: listed twice", m.id);
        if let Some((_, from)) = others.iter().find(|(o, _)| *o == m.id.to_ascii_lowercase()) {
            panic!("{}: the id is taken by {from} (an own rule's id must be unique across every origin)", m.id);
        }
        assert!(m.aliases.is_empty(), "{}: an own rule has no aliases", m.id);
        assert!(m.id.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && m.id.chars().all(|c| c.is_ascii_alphanumeric()), "{}: ids are UpperCamelCase", m.id);
    }
}

#[test]
fn set_names_are_not_another_tools() {
    let mut taken: Vec<String> = Vec::new();
    for (m, _) in detekt::known().into_iter().chain(lint::known()).chain(ktlint::known()) {
        taken.push(m.set.to_ascii_lowercase());
    }
    for (_, set, _) in detekt_versions::known_rules() {
        taken.push(set.to_ascii_lowercase());
    }
    for set in SETS {
        assert!(!taken.contains(&set.to_ascii_lowercase()), "set `{set}` is also another tool's set or category");
        assert!(!matches!(*set, "imported" | "all" | "greenlight"), "{set}");
        assert!(set.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{set}: kebab-case");
    }
}

#[test]
fn every_rule_is_in_a_set_of_its_module() {
    for (m, _) in rules() {
        assert!(SETS.contains(&m.set), "{}: unknown set {}", m.id, m.set);
        let module = MODULE_SETS.iter().find(|(id, _)| *id == m.id).map(|(_, s)| *s);
        assert_eq!(module, Some(m.set.replace('-', "_").as_str()), "{}: its file is under own/{}/", m.id, m.set.replace('-', "_"));
    }
}

#[test]
fn heuristic_rules_are_info_and_off_by_default() {
    for (m, r) in rules() {
        if r.heuristic {
            assert!(!m.default_active, "{}: a heuristic rule runs only when named", m.id);
            assert_eq!(m.severity, HEURISTIC_SEVERITY, "{}", m.id);
            assert_ne!(r.autofix, Autofix::Safe, "{}: a heuristic finding is not certain, its fix cannot be safe", m.id);
        } else {
            assert!(m.default_active, "{}: a rule that is not heuristic runs with its set", m.id);
            assert_eq!(m.severity, Severity::Warning, "{}", m.id);
        }
        assert!(!r.summary.is_empty() && !r.rationale.is_empty() && !r.how_to_fix.is_empty(), "{}", m.id);
        assert!(!r.before.is_empty() && !r.after.is_empty() && r.before != r.after, "{}", m.id);
        for o in r.options {
            assert!(!matches!(o.key, "enabled" | "severity" | "include" | "exclude"), "{}: option {}", m.id, o.key);
            assert!(o.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{}: option {} is kebab-case", m.id, o.key);
        }
    }
}

#[test]
fn lookups_find_each_rule_by_its_meta_and_id() {
    for (m, r) in rules() {
        assert!(std::ptr::eq(remedy(m).unwrap(), *r));
        assert!(std::ptr::eq(by_id(m.id).unwrap().0, *m));
        assert!(set_rules(m.set).any(|id| id == m.id));
    }
    assert!(by_id("MagicNumber").is_none());
    let mut r = Registry { kt: Vec::new(), checks: Vec::new() };
    register(&mut r);
    assert_eq!(r.checks.len(), rules().len());
    for (c, (m, _)) in r.checks.iter().zip(rules()) {
        assert_eq!(c.issues().len(), 1);
        assert!(std::ptr::eq(c.issues()[0], *m), "{}: registered in the order of the list", m.id);
    }
}

#[test]
fn every_own_rule_set_has_at_least_one_safe_autofix() {
    for &set in SETS {
        let safe_count = rules().iter().filter(|(m, r)| m.set == set && r.autofix == Autofix::Safe).count();
        assert!(safe_count >= 1, "greenlight own rule set `{set}` must include at least one Autofix::Safe rule");
    }
}
