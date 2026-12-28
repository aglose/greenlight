use greenlight::{
    config::{Config, DetektTypeResolution},
    engine::Engine,
    yaml,
};

const IDS: [&str; 10] = [
    "ConditionHoist",
    "InvalidReadOnlyComposable",
    "MissingNonRestartableComposable",
    "MissingReadOnlyComposable",
    "ModifierShouldBeForwardedToEveryBranch",
    "StaleRememberUpdatedStateInRemember",
    "UnnecessaryComposable",
    "UnnecessaryLaunchedEffect",
    "VarsWithoutStateBacking",
    "Deprecation",
];

fn config() -> Config {
    let mut cfg = Config::new("tests/fixtures/types/UnnecessaryComposable".into());
    cfg.lint_enabled = false;
    cfg
}

fn check(cfg: Config, enabled: &[&str]) -> Engine {
    let engine = Engine::new(cfg);
    for id in IDS {
        let index = engine
            .metas
            .iter()
            .position(|m| m.id == id)
            .unwrap_or_else(|| panic!("unregistered {id}"));
        assert!(!engine.metas[index].default_active, "{id}");
        assert_eq!(engine.states[index].active, enabled.contains(&id), "{id}");
    }
    engine
}

#[test]
fn blanket_settings_do_not_opt_in() {
    check(config(), &[]);
    let mut cfg = config();
    cfg.detekt = yaml::parse("Compose:\n  active: true\npotential-bugs:\n  active: true\n");
    cfg.detekt_all_rules = true;
    cfg = check(cfg, &[]).cfg;
    cfg.only_sets = vec!["Compose".into()];
    let engine = check(cfg, &[]);
    assert!(!engine.needs_types());
    assert_eq!(engine.run().stats.sem_files, 0);
}

#[test]
fn explicit_yaml_respects_parent() {
    let mut cfg = config();
    cfg.detekt = yaml::parse("Compose:\n  UnnecessaryComposable:\n    active: true\npotential-bugs:\n  Deprecation:\n    active: true\n");
    check(cfg, &["UnnecessaryComposable", "Deprecation"]);
    let mut cfg = config();
    cfg.detekt =
        yaml::parse("Compose:\n  active: false\n  UnnecessaryComposable:\n    active: true\n");
    check(cfg, &[]);
}

#[test]
fn named_rules_require_semantic_analysis() {
    let named = || {
        let mut cfg = config();
        cfg.only = IDS.iter().map(|id| id.to_string()).collect();
        cfg
    };
    assert!(check(named(), &IDS).needs_types());
    let mut cfg = named();
    cfg.detekt_type_resolution = DetektTypeResolution::Auto;
    assert_eq!(check(cfg, &IDS).run().stats.sem_files, 0);
    let mut cfg = named();
    cfg.types_enabled = false;
    assert!(!check(cfg, &[]).needs_types());
    let mut cfg = named();
    cfg.detekt_type_resolution = DetektTypeResolution::Off;
    assert!(!check(cfg, &[]).needs_types());
}
