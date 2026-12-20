//! What an own rule's file needs, in one import.

pub use crate::rules::lint::types::{Callee, Typed};
pub use crate::rules::own::{ask, edit, Autofix, OptionDoc, Remedy};
pub use crate::rules::prelude::*;
pub use crate::rules::Edit;
pub use crate::sem::ty::{self, Ty};
pub use crate::sem::{Sig, SigKind};
