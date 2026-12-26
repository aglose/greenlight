//! Loading: discovery, lowering and admission of the rule modules of a run, once per run.
//! **Frozen interface (E0); owner: P-lower.** Frozen: `Loaded`, `LoadedModule`, `SetLoad`,
//! `RuleLoad`, `load`.
//!
//! `load` reads every module (`discover::discover_indexed`: one parse per file), lowers it
//! (`lower::lower`) and admits each provider and rule (`admit`). The result is shared by the
//! main run and its `[[detekt.sets]]` runs (`run::Session::loaded`) and by every worker thread
//! (it holds no `Rc`). `loaded.rules[m][s][r]` is the rule `inventory.modules[m].rule_sets[s]
//! .rules[r]`.

#![allow(dead_code)]

use super::admit::{self, Rows, TableRows};
use super::allow::Table;
use super::index::ModuleIndex;
use super::ir::{ClassId, Factory, RuleEntry};
use super::lower::{self, Lowered};
use super::spec::{Admission, ApiGen, Inventory, Refusal, RefusalKind, RuleSetSpec, RuleSpec, SourceModule, SrcLoc};
use std::path::Path;

/// Every module of a run, read, lowered and admitted.
#[derive(Debug, Default)]
pub struct Loaded {
    pub inventory: Inventory,
    /// By module, as `inventory.modules`.
    pub modules: Vec<LoadedModule>,
}

#[derive(Debug, Default)]
pub struct LoadedModule {
    pub lowered: Lowered,
    pub(super) code: std::sync::Arc<super::bytecode::Code>,
    /// By rule set, as the inventory module's `rule_sets`.
    pub sets: Vec<SetLoad>,
}

#[derive(Debug)]
pub struct SetLoad {
    pub provider: Admission,
    /// By rule, as the set's `rules`.
    pub rules: Vec<RuleLoad>,
}

#[derive(Debug)]
pub struct RuleLoad {
    pub admission: Admission,
    /// What runs, for an admitted rule.
    pub entry: Option<RuleEntry>,
}

impl RuleLoad {
    pub fn admitted(&self) -> bool {
        matches!(self.admission, Admission::Admitted) && self.entry.is_some()
    }

    pub fn refusal(&self) -> Option<&Refusal> {
        match &self.admission {
            Admission::Refused(r) => Some(r),
            Admission::Admitted => None,
        }
    }
}

impl Loaded {
    pub fn rule(&self, module: usize, set: usize, rule: usize) -> Option<&RuleLoad> {
        self.modules.get(module)?.sets.get(set)?.rules.get(rule)
    }
}

/// Read, lower and admit the modules `dirs` (relative to `root`).
pub fn load(root: &Path, dirs: &[String]) -> Loaded {
    load_with(root, dirs, &TableRows(Table::global()))
}

/// `load` against a view of the builtin table (`admit::AssumeRows` for the language-only
/// partition, a test's fake table).
pub fn load_with(root: &Path, dirs: &[String], rows: &dyn Rows) -> Loaded {
    let (inventory, indexes) = super::discover::discover_indexed(root, dirs);
    // Each module is lowered alone: a name another module declares is refused, not assumed.
    let pkgs: Vec<Vec<String>> = indexes.iter().map(|i| {
        let mut p: Vec<String> = i.iter().flat_map(|i| i.files.iter().map(|f| f.package.clone())).filter(|p| !p.is_empty()).collect();
        p.sort();
        p.dedup();
        p
    }).collect();
    let modules = inventory.modules.iter().zip(&indexes).enumerate().map(|(k, (m, idx))| {
        let mut foreign: Vec<String> = pkgs.iter().enumerate().filter(|&(j, _)| j != k).flat_map(|(_, p)| p.iter().cloned()).collect();
        foreign.sort();
        foreign.dedup();
        load_module(m, idx.as_ref(), rows, &foreign)
    }).collect();
    Loaded { inventory, modules }
}

/// The generation of a module: its rule sets', when they agree.
fn module_gen(m: &SourceModule) -> Option<ApiGen> {
    let mut gens = m.rule_sets.iter().map(|s| s.api);
    let first = gens.next()?;
    gens.all(|g| g == first).then_some(first)
}

fn load_module(m: &SourceModule, idx: Option<&ModuleIndex>, rows: &dyn Rows, foreign: &[String]) -> LoadedModule {
    let gen = module_gen(m);
    let lowered = match idx {
        Some(idx) => lower::lower_in(gen, idx, rows, foreign),
        None => Lowered::default(),
    };
    let sets = m.rule_sets.iter().map(|s| load_set(&lowered, idx, s, rows)).collect();
    let code = std::sync::Arc::new(super::bytecode::Code::compile(&lowered.program));
    LoadedModule { lowered, sets, code }
}

/// The index class a spec names: by simple name in the file of its location.
fn index_class(idx: &ModuleIndex, name: &str, file: &str) -> Option<u32> {
    (0..idx.classes.len() as u32).find(|&ci| {
        let c = idx.class(ci);
        c.name == name && idx.file(c.file).rel == file
    })
}

/// The program class of a spec's class, or why there is none (its file did not parse).
fn program_class(lowered: &Lowered, idx: Option<&ModuleIndex>, name: &str, loc: &SrcLoc) -> Result<ClassId, Refusal> {
    let ci = idx.and_then(|idx| index_class(idx, name, &loc.file));
    match ci.and_then(|ci| lowered.class_of(ci)) {
        Some(c) => Ok(c),
        None => Err(Refusal::new(RefusalKind::SyntaxError, name, loc.clone())),
    }
}

/// A rule's refusal because its provider is refused.
fn provider_refusal(set: &RuleSetSpec, e: &Refusal) -> Refusal {
    let mut via = vec![set.provider.clone()];
    via.extend(e.via.iter().cloned());
    Refusal { kind: RefusalKind::Provider, construct: format!("{} ({})", e.construct, e.kind.id()), loc: e.loc.clone(), via }
}

fn load_set(lowered: &Lowered, idx: Option<&ModuleIndex>, set: &RuleSetSpec, rows: &dyn Rows) -> SetLoad {
    let p = &lowered.program;
    let provider_class = program_class(lowered, idx, &set.provider, &set.loc);
    let provider = match &provider_class {
        Ok(c) => admit::admit_provider_with(p, rows, *c, set.api),
        Err(r) => Admission::Refused(r.clone()),
    };
    let rules = set.rules.iter().map(|r: &RuleSpec| {
        let refused = |e: Refusal| RuleLoad { admission: Admission::Refused(e), entry: None };
        let class = match program_class(lowered, idx, &r.class, &r.loc) {
            Ok(c) => c,
            Err(e) => return refused(e),
        };
        let factory = match provider_class.as_ref().ok().and_then(|&pc| lowered.factory(pc, class)) {
            Some(Ok(f)) => *f,
            Some(Err(e)) => return refused(e.clone()),
            None => Factory::Ctor(class),
        };
        // The rule's own refusal first, then its identity, then its provider's.
        let (admission, entry) = admit::admit_rule_with(p, rows, class, r.api, factory);
        if let Admission::Refused(e) = admission {
            return refused(e);
        }
        if r.id.is_none() {
            let what = r.id_problem.clone().unwrap_or_default();
            return refused(Refusal::new(RefusalKind::Identity, what, r.loc.clone()));
        }
        if let Admission::Refused(e) = &provider {
            return refused(provider_refusal(set, e));
        }
        RuleLoad { admission, entry }
    });
    let rules = rules.collect();
    SetLoad { provider, rules }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_reads_the_inventory_and_refuses_what_the_table_lacks() {
        let root = std::env::temp_dir().join(format!("gl-rulesrc-load-{}", std::process::id()));
        let dir = root.join("rules/src/main/kotlin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("P.kt"),
            "import dev.detekt.api.*\nimport org.jetbrains.kotlin.psi.KtClass\nclass P : RuleSetProvider {\n  override val ruleSetId = RuleSetId(\"team\")\n  override fun instance() = RuleSet(ruleSetId, listOf(::NoFoo, ::NoBar))\n}\nclass NoFoo(config: Config) : Rule(config, \"d\")\nclass NoBar(config: Config) : Rule(config, \"d\") {\n  override fun visitClass(klass: KtClass) {\n    klass.zork()\n  }\n}\n",
        )
        .unwrap();
        let l = load(&root, &["rules".to_string()]);
        std::fs::remove_dir_all(&root).ok();
        assert_eq!(l.inventory.rule_count(), 2, "{:?}", l.inventory);
        assert_eq!(l.modules.len(), 1);
        // Every row `NoFoo` reaches (`RuleSetId`, `RuleSet`, `Rule`'s constructor) is in the table.
        let r = l.rule(0, 0, 0).unwrap();
        assert!(r.admitted(), "{:?}", r.refusal());
        assert!(r.entry.is_some());
        // `NoBar` calls a member no row and no declaration has: refused at its place.
        let r = l.rule(0, 0, 1).unwrap();
        assert!(!r.admitted());
        let refusal = r.refusal().unwrap();
        assert!(matches!(&refusal.kind, RefusalKind::UnknownMember(m) if m.contains("zork")), "{refusal:?}");
        assert_eq!(refusal.loc.line, 10, "{refusal:?}");
        assert!(l.rule(0, 0, 2).is_none());
    }
}
