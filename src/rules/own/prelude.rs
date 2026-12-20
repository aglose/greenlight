//! What an own rule's file needs, in one import.

pub use crate::rules::lint::types::{Callee, Typed};
pub use crate::rules::own::{ask, edit, pure, stability, Autofix, OptionDoc, Remedy};
pub use crate::rules::prelude::*;
pub use crate::rules::Edit;
pub use crate::sem::ty::{self, Ty};
pub use crate::sem::{Sig, SigKind};

/// The identifier a node writes, without its backticks (`` `cb` `` is `cb`): every comparison of
/// a name an own rule makes goes through this (or `callee_name`), so an escaped reference is the
/// same name.
pub fn ident<'a>(f: &KtFile<'a>, n: u32) -> &'a [u8] {
    crate::sem::name_b(f.text(n))
}

/// `psi::callee_name` without the backticks: the name a call calls.
pub fn callee_name<'a>(f: &KtFile<'a>, call: u32) -> Option<&'a [u8]> {
    crate::rules::psi::callee_name(f, call).map(crate::sem::name_b)
}
