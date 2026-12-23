//! Rules of a project's own greenlight (`cli::run_with`) that were converted from its Kotlin
//! detekt rules: whether the Rust still speaks for the files it was made from.
use super::{Status, RuleSources};
use crate::config::Config;
use crate::rules::{Origin, Registry};

/// The files a rule was made from, relative to the project root, each with its `hash`: the
/// Kotlin it reaches, as `convert` read it, and its Rust, as compiled.
pub type MadeFrom = &'static [(&'static str, u64)];

/// FNV-1a of a file's text without `\r`, so that a checkout with other line ends is the same.
pub const fn hash(text: &[u8]) -> u64 {
    let (mut h, mut i) = (0xcbf2_9ce4_8422_2325, 0);
    while i < text.len() {
        if text[i] != b'\r' {
            h = (h ^ text[i] as u64).wrapping_mul(0x0100_0000_01b3);
        }
        i += 1;
    }
    h
}

/// Before the rule sources join a run: a converted rule whose files changed leaves the registry
/// where greenlight runs its Kotlin, and is an error where it cannot and the rule is on. The same for a rule of
/// `[detekt] own-rules` this binary does not have. Returns the errors.
pub fn settle(cfg: &mut Config, registry: &mut Registry) -> Vec<String> {
    let main = cfg.files_within.is_empty();
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    if main && cfg.detekt_enabled {
        let metas = registry.metas();
        for name in cfg.own_rules.iter().filter(|n| !metas.iter().any(|m| m.origin == Origin::Custom && format!("{}:{}", m.set, m.id) == **n)) {
            errors.push(format!("[detekt] own-rules names {name}, which this greenlight does not have: the project builds its own greenlight, and this is another one ({})", crate::cli::version_line()));
        }
    }
    let mut sources: Option<RuleSources> = None;
    registry.kt.retain(|r| {
        let Some(files) = r.made_from() else { return true };
        let m = r.meta();
        let differs = files.iter().find_map(|(path, h)| match std::fs::read(cfg.root.join(path)) {
            Ok(text) if hash(&text) == *h => None,
            Ok(_) => Some(format!("{path} is not the file it was built from")),
            Err(_) => Some(format!("{path} is missing")),
        });
        let kept_out = cfg.rule_sources_off.iter().any(|o| o == m.id);
        if differs.is_none() && kept_out {
            return false;
        }
        let sources = sources.get_or_insert_with(|| RuleSources::load(cfg, &[]));
        let row = sources.rows.iter().find(|row| sources.set_of(row).id.as_deref() == Some(m.set) && sources.rule_of(row).id.as_deref() == Some(m.id));
        let status = row.map(|row| &row.status);
        let Some(why) = differs else {
            let alone = !matches!(status, Some(Status::Runs | Status::Off(_))) && cfg.rule_state(m).active;
            if alone && !cfg.own_rules.iter().any(|n| *n == format!("{}:{}", m.set, m.id)) {
                errors.push(format!("{} > {} runs only in this project's own greenlight: add \"{}:{}\" to `[detekt] own-rules`, so that another greenlight refuses the project instead of leaving the rule out", m.set, m.id, m.set, m.id));
            }
            return true;
        };
        let no_kotlin = match row.map(|row| &row.status) {
            Some(Status::NotRun(no)) => format!("greenlight cannot run its Kotlin ({no})"),
            Some(status) => {
                if *status == Status::Runs {
                    warnings.push(format!("{} > {}: {why}; its Kotlin runs instead of its Rust", m.set, m.id));
                }
                return false;
            }
            None if cfg.rule_state(m).active => "no rule source has it".to_string(),
            None => return true,
        };
        errors.push(format!("{} > {}: {why}, and {no_kotlin}: bring its Rust up to date and rebuild this project's greenlight", m.set, m.id));
        true
    });
    if main {
        cfg.warnings.extend(warnings);
    }
    errors
}
