//! greenlight: detekt's rules, Android lint's checks, compose-rules and ktlint as one fast check.
//!
//! One library, no dependencies. The `greenlight` binary is a one-line `main` over [`cli::run`];
//! everything it does is here.
//!
//! # The supported surface
//!
//! A crate that depends on `greenlight` (a rule crate that builds its own `greenlight`, or a plugin)
//! should use only these. They are documented and kept stable within a major version:
//!
//! - [`cli::run`] and [`cli::run_with`]: the whole command line, as the binary runs it;
//!   `run_with` adds a crate's own rules to the registry first (`examples/custom_greenlight.rs`,
//!   `examples/ported_greenlight.rs`).
//! - [`api`]: rules shaped like a lint `Detector` ([`api::lint`]) and a detekt `Rule`
//!   ([`api::detekt`]), with type queries. The easiest way to port a rule you already have.
//! - [`rules`]: the interfaces the built-in rules implement ([`rules::KtRule`],
//!   [`rules::LintCheck`], [`rules::Registry`], [`rules::RuleMeta`], [`rules::Sink`]), with
//!   [`rules::prelude`] (everything a rule file needs, in one import) and [`rules::psi`] (the
//!   tree helpers they share). Not their second-pass hooks (`sem_kinds`, `sem_node`,
//!   `wants_sem_file`, `sem_file`): those take the engine's own resolver, which is internal. A
//!   rule that needs types is written with [`api`], whose type queries are part of the surface.
//! - [`java`]: `java.lang.Character`'s classifications, exactly, for rules that must answer as
//!   the Java original does (also [`rules::prelude`]'s `java`).
//! - [`kotlin`] and [`xml`]: the syntax trees those rules read ([`kotlin::KtFile`],
//!   [`xml::XmlFile`]).
//! - [`plugin`] and [`export_plugin!`]: rules built as a shared library that a `greenlight` loads at
//!   run time, and the versioned C interface between the two (`docs/CUSTOM-RULES.md`, section 3).
//!
//! `docs/CUSTOM-RULES.md` walks through all three ways of adding rules (YAML rule packs, Rust rule
//! crates, plugins).
//!
//! # Everything else
//!
//! The other modules (the engine, the configuration, the type resolver, the reports, the built-in
//! rules themselves, …) are public only so that greenlight's own binary, tests and tools can reach
//! them. They are hidden from these docs and are **not** semver-stable: they change whenever the
//! engine does. Depend on them at your own risk.

// --- The supported surface ----------------------------------------------------------------------

pub mod api;
pub mod cli;
pub mod java;
pub mod kotlin;
pub mod plugin;
pub mod rules;
pub mod xml;

// --- Internal: public for greenlight's own binary, tests and tools; not semver-stable ------------

#[doc(hidden)] // internal, not semver-stable
pub mod baseline;
#[doc(hidden)] // internal, not semver-stable
pub mod baseline_import;
#[doc(hidden)] // internal, not semver-stable
pub mod catalog;
#[doc(hidden)] // internal, not semver-stable
pub mod classpath;
#[doc(hidden)] // internal, not semver-stable (rules read their options through `rules::prelude::RuleConfig`)
pub mod config;
#[doc(hidden)] // internal, not semver-stable
pub mod custom;
#[doc(hidden)] // internal, not semver-stable
pub mod editorconfig;
#[doc(hidden)] // internal, not semver-stable
pub mod engine;
#[doc(hidden)] // internal, not semver-stable
pub mod glob;
#[doc(hidden)] // internal, not semver-stable
pub mod image;
#[doc(hidden)] // internal, not semver-stable
pub mod import;
#[doc(hidden)] // internal, not semver-stable
pub mod init;
#[doc(hidden)] // internal, not semver-stable
pub mod json;
#[doc(hidden)] // internal, not semver-stable
pub mod lint_handoff;
#[doc(hidden)] // internal, not semver-stable
pub mod lintjars;
#[doc(hidden)] // internal, not semver-stable
pub mod lintfix;
#[doc(hidden)] // internal, not semver-stable
pub mod lintopts;
#[doc(hidden)] // internal, not semver-stable
pub mod lsp;
#[doc(hidden)] // internal, not semver-stable
pub mod mcp;
#[doc(hidden)] // internal, not semver-stable
pub mod ownfix;
#[doc(hidden)] // internal, not semver-stable
pub mod model;
#[doc(hidden)] // internal, not semver-stable
pub mod oracle;
#[doc(hidden)] // internal, not semver-stable
pub mod paths;
#[doc(hidden)] // internal, not semver-stable (rules reach its facts through `rules::prelude`)
pub mod project;
#[doc(hidden)] // internal, not semver-stable (rules reach it through `rules::prelude::Regex`)
pub mod regex;
#[doc(hidden)] // internal, not semver-stable
pub mod report;
#[doc(hidden)] // internal, not semver-stable (a project's detekt rules read from source: `[detekt] rule-sources`)
pub mod rulesrc;
#[doc(hidden)] // internal, not semver-stable
pub mod sem;
#[doc(hidden)] // internal, not semver-stable
pub mod skipped;
#[doc(hidden)] // internal, not semver-stable
pub mod signature;
#[doc(hidden)] // internal, not semver-stable
pub mod targets;
#[doc(hidden)] // internal, not semver-stable
pub mod yaml;
#[cfg(test)]
mod test_support;
