mod made_from;
mod rules {
    pub mod no_blocking_sleep;
    pub mod no_forbidden_import;
    pub mod no_run_catching;
    pub mod route_format;
}
use greenlight::api::psi::prelude::*;

fn register(registry: &mut Registry) {
    RuleSet::v2("AcmeRules")
        .rule("RunCatchingMisuse", rules::no_run_catching::NoRunCatching::new)
        .made_from(made_from::RUN_CATCHING_MISUSE)
        .rule("NoBlockingSleep", rules::no_blocking_sleep::NoBlockingSleep::new)
        .made_from(made_from::NO_BLOCKING_SLEEP)
        .rule("NoForbiddenImport", rules::no_forbidden_import::NoForbiddenImport::new)
        .made_from(made_from::NO_FORBIDDEN_IMPORT)
        .rule("RouteFormat", rules::route_format::RouteFormat::new)
        .made_from(made_from::ROUTE_FORMAT)
        .register(registry);
}
fn main() {
    std::process::exit(greenlight::cli::run_with(std::env::args().collect(), register));
}
