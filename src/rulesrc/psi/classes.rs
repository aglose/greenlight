//! PSI classes. **Frozen interface (E0); owner: P-psi.** The table is `gen::CLASSES`, generated
//! by `tools/rulesrc/gen-rust.py` from the reflection dumps of both pinned compilers; classes
//! are referred to by name (`by_name`), never by number: the numbering changes whenever the
//! table is regenerated.
//!
//! One table serves both generations: a class absent in a generation has `None` there
//! (`KtCompanionBlock` is 2.x only), and supertypes may differ (`KtCallExpression` is a
//! `KtElementImpl` in 1.23.8 and a stub-based element in 2.x): always ask with the generation.

use super::gen::CLASSES;
use super::visit::VisitMethod;
use crate::rulesrc::spec::ApiGen;

/// A PSI class: index into `gen::CLASSES`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PsiClass(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsiKind {
    Class,
    Abstract,
    Interface,
}

/// A class in one generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenInfo {
    /// Every supertype, transitive, classes and interfaces, as indices into `CLASSES`.
    pub ancestors: &'static [u16],
    /// The visitor method its `accept` calls (index into that generation's visitor table);
    /// `None` when it does not override `accept` (then a supertype's applies, down to
    /// `visitElement`).
    pub accept: Option<u16>,
}

/// One PSI class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PsiClassInfo {
    /// Simple name: `KtCallExpression`.
    pub name: &'static str,
    /// Fully qualified, unshaded: `org.jetbrains.kotlin.psi.KtCallExpression`,
    /// `com.intellij.psi.PsiElement` (1.x modules import the latter as
    /// `org.jetbrains.kotlin.com.intellij.psi.PsiElement`; `by_fq` accepts both).
    pub fq: &'static str,
    pub kind: PsiKind,
    /// detekt 1.23.8's compiler.
    pub v1: Option<GenInfo>,
    /// detekt 2.0.0-alpha.5 / alpha.7's compiler.
    pub v2: Option<GenInfo>,
    /// Added by the generator by hand (IntelliJ and KDoc classes the reflection dump does not
    /// cover): to be proven like the rest.
    pub hand: bool,
}

impl PsiClassInfo {
    pub fn gen(&self, gen: ApiGen) -> Option<&GenInfo> {
        match gen {
            ApiGen::V1 => self.v1.as_ref(),
            ApiGen::V2 => self.v2.as_ref(),
        }
    }
}

impl PsiClass {
    /// `com.intellij.psi.PsiElement`: the generator puts it first.
    pub const PSI_ELEMENT: PsiClass = PsiClass(0);

    pub fn info(self) -> &'static PsiClassInfo {
        &CLASSES[self.0 as usize]
    }

    pub fn name(self) -> &'static str {
        self.info().name
    }

    /// Whether the class exists in a generation.
    pub fn exists_in(self, gen: ApiGen) -> bool {
        self.info().gen(gen).is_some()
    }
}

/// A class by simple name.
pub fn by_name(name: &str) -> Option<PsiClass> {
    CLASSES.iter().position(|c| c.name == name).map(|i| PsiClass(i as u16))
}

/// A class by fully qualified name, the shaded IntelliJ package of detekt 1.x included.
pub fn by_fq(fq: &str) -> Option<PsiClass> {
    if fq.is_empty() {
        return None;
    }
    let unshaded = match fq.strip_prefix("org.jetbrains.kotlin.com.intellij.") {
        Some(rest) => format!("com.intellij.{rest}"),
        None => fq.to_string(),
    };
    CLASSES.iter().position(|c| c.fq == unshaded).map(|i| PsiClass(i as u16))
}

/// Whether `a` is `b` or a subtype of it, in a generation.
pub fn is_subclass(gen: ApiGen, a: PsiClass, b: PsiClass) -> bool {
    a == b || a.info().gen(gen).is_some_and(|g| g.ancestors.contains(&b.0))
}

/// The visitor method `accept` calls on an element of class `c`: its own override, else the
/// nearest supertype's, else `visitElement`. Ancestors are listed by index, not by depth, so the
/// nearest overriding supertype is the one no other overriding ancestor descends from.
#[inline]
pub fn accept_of(gen: ApiGen, c: PsiClass) -> VisitMethod {
    static T: std::sync::OnceLock<[Vec<VisitMethod>; 2]> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| [ApiGen::V1, ApiGen::V2].map(|g| (0..CLASSES.len()).map(|i| accept_of_slow(g, PsiClass(i as u16))).collect()));
    t[(gen == ApiGen::V2) as usize][c.0 as usize]
}

fn accept_of_slow(gen: ApiGen, c: PsiClass) -> VisitMethod {
    let Some(g) = c.info().gen(gen) else { return VisitMethod::ELEMENT };
    if let Some(m) = g.accept {
        return VisitMethod(m);
    }
    let overriding: Vec<PsiClass> = g.ancestors.iter().map(|&a| PsiClass(a)).filter(|a| a.info().gen(gen).is_some_and(|i| i.accept.is_some())).collect();
    let nearest = overriding.iter().find(|&&a| !overriding.iter().any(|&o| o != a && is_subclass(gen, o, a)));
    match nearest.and_then(|a| a.info().gen(gen)).and_then(|i| i.accept) {
        Some(m) => VisitMethod(m),
        None => VisitMethod::ELEMENT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rulesrc::psi::visit;

    #[test]
    fn classes_are_found_by_name_and_either_package() {
        let e = by_name("PsiElement").unwrap();
        assert_eq!(e, PsiClass::PSI_ELEMENT);
        assert_eq!(by_fq("com.intellij.psi.PsiElement"), Some(e));
        assert_eq!(by_fq("org.jetbrains.kotlin.com.intellij.psi.PsiElement"), Some(e));
        assert_eq!(by_fq("org.jetbrains.kotlin.psi.KtCallExpression"), by_name("KtCallExpression"));
        assert_eq!(by_fq(""), None);
    }

    #[test]
    fn subclassing_follows_each_generations_supertypes() {
        let call = by_name("KtCallExpression").unwrap();
        let expr = by_name("KtExpression").unwrap();
        let file = by_name("KtFile").unwrap();
        for gen in ApiGen::ALL {
            assert!(is_subclass(gen, call, expr));
            assert!(is_subclass(gen, call, PsiClass::PSI_ELEMENT));
            assert!(!is_subclass(gen, expr, call));
            assert!(!is_subclass(gen, file, expr));
        }
        let companion = by_name("KtCompanionBlock").unwrap();
        assert!(!companion.exists_in(ApiGen::V1) && companion.exists_in(ApiGen::V2));
    }

    #[test]
    fn accept_calls_the_classes_visitor_method() {
        for gen in ApiGen::ALL {
            let m = accept_of(gen, by_name("KtCallExpression").unwrap());
            assert_eq!(visit::info(gen, m).name, "visitCallExpression");
            let m = accept_of(gen, by_name("KtFile").unwrap());
            assert_eq!(visit::info(gen, m).name, "visitKtFile");
            // KtClass overrides accept; KtClassOrObject's is visitClassOrObject... through
            // KtElementImplStub: whatever it is, it is not visitElement.
            assert_ne!(accept_of(gen, by_name("KtClass").unwrap()), VisitMethod::ELEMENT);
            assert_eq!(accept_of(gen, PsiClass::PSI_ELEMENT), VisitMethod::ELEMENT);
        }
    }
}
