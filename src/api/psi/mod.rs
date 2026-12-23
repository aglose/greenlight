//! detekt rules in Rust that read like the Kotlin ones: PSI classes, `KtVisitorVoid`'s methods, detekt's `Entity`,
//! `Finding` and `config(default)`, over the view of the file greenlight's own source rules run on (`rulesrc::psi`).
//!
//! `use greenlight::api::psi::prelude::*;`
mod generated;
pub mod kotlin;
mod runtime;

pub mod prelude {
    pub use super::generated::*;
    pub use super::kotlin::throw;
    pub use super::runtime::{CodeSmell, Config, Cx, Entity, Finding, FqName, ImportPath, Issue, KtToken, Name, Psi, PsiTreeUtil, KtPsiUtil, RuleSet, TextRange};
    pub use crate::rules::Registry;
    pub use crate::rulesrc::converted::hash;
}
pub(crate) use runtime::{attach, catching};
