//! `[greenlight]`, `[greenlight.<set>]` and `[greenlight.<set>.<Rule>]`: the settings of
//! greenlight's own rules (`rules::own`). With none of these tables every own rule is off.
//!
//! ```toml
//! [greenlight]                 # the family: enabled = false turns every own rule off
//! exclude = ["**/generated/**"]  # include / exclude: the files no own rule looks at
//!
//! [greenlight.algorithms]      # a set: its rules that are not heuristic run
//! enabled = true
//! severity = "warning"         # info | warning | error, for each rule of the set
//!
//! [greenlight.algorithms.RegexInLoop]   # one rule: on or off, heuristic or not
//! enabled = true
//! ```
//!
//! The most specific setting wins: a rule's `enabled` over its set's; `[greenlight] enabled =
//! false` over both. A key a table does not know, a set or a rule greenlight does not have, or a
//! rule under another set than its own is an error of `Config::load`.

use crate::rules::Severity;
use crate::yaml::Yaml;

/// What the `[greenlight…]` tables say.
#[derive(Default, Clone, Debug)]
pub struct OwnConfig {
    /// `[greenlight] enabled`: `Some(false)` turns every own rule off (`--only` aside).
    pub enabled: Option<bool>,
    /// `[greenlight] include` / `exclude`: the files own rules look at, within the project's.
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sets: Vec<OwnSet>,
    pub rules: Vec<OwnRule>,
}

/// One `[greenlight.<set>]` table.
#[derive(Default, Clone, Debug)]
pub struct OwnSet {
    pub name: String,
    pub enabled: Option<bool>,
    pub severity: Option<Severity>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

/// One `[greenlight.<set>.<Rule>]` table.
#[derive(Clone, Debug)]
pub struct OwnRule {
    pub id: String,
    pub enabled: Option<bool>,
    pub severity: Option<Severity>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    /// The rule's options (the table's other keys), as the map `RuleConfig` reads.
    pub options: Yaml,
}

impl OwnConfig {
    pub fn set(&self, name: &str) -> Option<&OwnSet> {
        self.sets.iter().find(|s| s.name == name)
    }

    pub fn rule(&self, id: &str) -> Option<&OwnRule> {
        self.rules.iter().find(|r| r.id == id)
    }

    /// Whether a table turns some set or rule on.
    pub fn any_on(&self) -> bool {
        self.sets.iter().any(|s| s.enabled == Some(true)) || self.rules.iter().any(|r| r.enabled == Some(true))
    }

    /// One `key = value` of a `[greenlight…]` table; `section` is the table's name as written
    /// between the brackets. The error says what is wrong, without the file and line.
    pub fn set_key(&mut self, section: &str, key: &str, value: &str) -> Result<(), String> {
        let rest = match section.strip_prefix("greenlight") {
            Some("") => None,
            Some(r) => Some(r.strip_prefix('.').ok_or_else(|| format!("unknown table [{section}]"))?),
            None => return Err(format!("unknown table [{section}]")),
        };
        let Some(rest) = rest else {
            return match key {
                "enabled" => {
                    self.enabled = Some(super::toml_bool(value).ok_or("[greenlight] enabled must be true or false")?);
                    Ok(())
                }
                "include" => {
                    self.include = super::toml_list(value);
                    Ok(())
                }
                "exclude" => {
                    self.exclude = super::toml_list(value);
                    Ok(())
                }
                _ => Err(format!("unknown key `{key}` in [greenlight] (known: enabled, include, exclude; a set's settings go in [greenlight.<set>])")),
            };
        };
        let sets = crate::rules::own::SETS;
        let (set, rule) = match rest.split_once('.') {
            Some((s, r)) => (s, Some(r)),
            None => (rest, None),
        };
        if !sets.contains(&set) {
            return Err(format!("[{section}]: greenlight has no rule set `{set}` (its sets: {})", sets.join(", ")));
        }
        let Some(id) = rule else {
            let s = match self.sets.iter().position(|s| s.name == set) {
                Some(i) => &mut self.sets[i],
                None => {
                    self.sets.push(OwnSet { name: set.to_string(), ..OwnSet::default() });
                    self.sets.last_mut().expect("just pushed")
                }
            };
            return match key {
                "enabled" => {
                    s.enabled = Some(super::toml_bool(value).ok_or_else(|| format!("[{section}] enabled must be true or false"))?);
                    Ok(())
                }
                "severity" => {
                    s.severity = Some(severity(section, value)?);
                    Ok(())
                }
                "include" => {
                    s.include = super::toml_list(value);
                    Ok(())
                }
                "exclude" => {
                    s.exclude = super::toml_list(value);
                    Ok(())
                }
                _ => Err(format!("unknown key `{key}` in [{section}] (known: enabled, severity, include, exclude; a rule's settings go in [{section}.<Rule>])")),
            };
        };
        let Some((meta, remedy)) = crate::rules::own::by_id(id) else {
            let ids: Vec<&str> = crate::rules::own::set_rules(set).collect();
            let known = if ids.is_empty() { "it has none yet".to_string() } else { format!("its rules: {}", ids.join(", ")) };
            return Err(format!("[{section}]: set `{set}` has no rule `{id}` ({known})"));
        };
        if meta.set != set {
            return Err(format!("[{section}]: {id} is in set `{}`, not `{set}`: write [greenlight.{}.{id}]", meta.set, meta.set));
        }
        let r = match self.rules.iter().position(|r| r.id == id) {
            Some(i) => &mut self.rules[i],
            None => {
                self.rules.push(OwnRule { id: id.to_string(), enabled: None, severity: None, include: Vec::new(), exclude: Vec::new(), options: Yaml::Map(Vec::new()) });
                self.rules.last_mut().expect("just pushed")
            }
        };
        match key {
            "enabled" => r.enabled = Some(super::toml_bool(value).ok_or_else(|| format!("[{section}] enabled must be true or false"))?),
            "severity" => r.severity = Some(severity(section, value)?),
            "include" => r.include = super::toml_list(value),
            "exclude" => r.exclude = super::toml_list(value),
            k if remedy.options.iter().any(|o| o.key == k) => {
                let v = if value.trim_start().starts_with('[') { Yaml::List(super::toml_list(value).into_iter().map(Yaml::Scalar).collect()) } else { Yaml::Scalar(super::toml_str(value)) };
                if let Yaml::Map(m) = &mut r.options {
                    m.push((k.to_string(), v));
                }
            }
            _ => {
                let mut known = vec!["enabled", "severity", "include", "exclude"];
                known.extend(remedy.options.iter().map(|o| o.key));
                return Err(format!("unknown key `{key}` in [{section}] (known: {})", known.join(", ")));
            }
        }
        Ok(())
    }
}

/// `severity = "info" | "warning" | "error"`.
fn severity(section: &str, value: &str) -> Result<Severity, String> {
    match super::toml_str(value).as_str() {
        "info" => Ok(Severity::Info),
        "warning" => Ok(Severity::Warning),
        "error" => Ok(Severity::Error),
        v => Err(format!("[{section}] severity must be \"info\", \"warning\" or \"error\", not `{v}`")),
    }
}
