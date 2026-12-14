//! detekt `UnsafeCast` (potential-bugs).
//!
//! detekt source: detekt-rules-potential-bugs/src/main/kotlin/dev/detekt/rules/potentialbugs/UnsafeCast.kt
//! Default options: {}
//!
//! A rule of the second pass. Reports `expr as T` and `expr as? T` when the Kotlin compiler emits
//! `CAST_NEVER_SUCCEEDS`: the left operand's type (with smart casts) and `T` are provably disjoint
//! (matching Kotlin FIR's `FirCastOperatorsChecker` / `shouldReportAsPerRules1`), excluding cases
//! where the compiler emits another diagnostic (`UNSAFE_CAST_RELYING_ON_NULL`,
//! `SAFE_CAST_RELYING_ON_NULL`, `NUMERIC_CAST_NEVER_SUCCEEDS_BUT_CAN_BE_REPLACED_WITH_TO_CALL`,
//! `USELESS_CAST`) or `@Suppress("CAST_NEVER_SUCCEEDS")` suppresses it. Stays silent on any
//! `Unknown` type or incomplete supertype hierarchy.

use crate::classpath::{self as cp, ClassKind};
use crate::rules::prelude::*;
use crate::sem::flow::{compiler_suppressed, Nn};
use crate::sem::stub::{flag, DeclKind};
use crate::sem::ty::{self, Null, Ty};
use crate::sem::{Cls, Sem};

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "UnsafeCast",
    origin: Origin::Detekt,
    set: "potential-bugs",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &["UNCHECKED_CAST"],
};

#[derive(Default)]
pub struct Rule;

fn is_primitive_or_unsigned_number(fq: &str) -> bool {
    matches!(
        fq,
        "kotlin.Byte"
            | "kotlin.Short"
            | "kotlin.Int"
            | "kotlin.Long"
            | "kotlin.Float"
            | "kotlin.Double"
            | "kotlin.UByte"
            | "kotlin.UShort"
            | "kotlin.UInt"
            | "kotlin.ULong"
    )
}

fn is_jvm_builtin_interface(fq: &str) -> bool {
    matches!(
        fq,
        "java.io.Serializable"
            | "kotlin.Cloneable"
            | "java.lang.Cloneable"
            | "java.lang.constant.Constable"
            | "java.lang.constant.ConstantDesc"
    )
}

/// Class shape for `shouldReportAsPerRules1`: returns `Some((is_class, is_final, is_jvm_builtin_like))`
/// or `None` when the class cannot be resolved or is `expect` (whose `actual` may be a typealias).
fn class_shape(cx: &mut Sem, fq: &str) -> Option<(bool, bool, bool)> {
    match cx.class(fq)? {
        Cls::Proj(id) => {
            let d = cx.w.decl(id);
            if d.flags & flag::EXPECT != 0 || d.kind == DeclKind::TypeAlias {
                return None;
            }
            let is_class = d.kind != DeclKind::Interface;
            let is_final = is_class && (d.flags & (flag::OPEN | flag::ABSTRACT | flag::SEALED)) == 0;
            let builtin_like = d.kind == DeclKind::EnumClass;
            Some((is_class, is_final, builtin_like))
        }
        Cls::Lib(lib) => {
            let is_class = lib.kind != ClassKind::Interface;
            let is_final = is_class
                && (lib.flags & cp::class_flags::FINAL) != 0
                && (lib.flags & (cp::class_flags::OPEN | cp::class_flags::ABSTRACT | cp::class_flags::SEALED)) == 0;
            let builtin_like = lib.origin == cp::Origin::Builtin || lib.kind == ClassKind::EnumClass;
            Some((is_class, is_final, builtin_like))
        }
    }
}

fn may_implement_jvm_builtin_interface(cx: &mut Sem, fq: &str, non_null: &Ty, builtin_like: bool) -> bool {
    builtin_like
        || fq == "kotlin.Throwable"
        || fq == "kotlin.Enum"
        || !matches!(cx.as_super(non_null, "kotlin.Throwable"), Err(()))
        || !matches!(cx.as_super(non_null, "kotlin.Enum"), Err(()))
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::BinaryWithType]
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(op) = f.tree.child(n, K::OperationRef) else { return };
        let is_safe = match f.first_tok(op).kind {
            T::As => false,
            T::AsSafe => true,
            _ => return,
        };
        if compiler_suppressed(f, n, "CAST_NEVER_SUCCEEDS") {
            return;
        }
        let Some(left) = f.tree.first_child(n) else { return };
        let Some(right) = f.tree.child(n, K::TypeReference) else { return };

        let r_ty = cx.type_of_ref(right);
        let r_can_be_null = match &r_ty {
            Ty::Class { fq, null, .. } => {
                if &**fq == "kotlin.Any" && (*null != Null::NotNull || f.text(left) != b"null") {
                    return;
                }
                *null != Null::NotNull
            }
            Ty::Param { null, .. } => {
                if *null != Null::NotNull || f.text(left) != b"null" {
                    return;
                }
                false
            }
            Ty::Unknown => return,
        };

        let is_null_lit = f.text(left) == b"null";
        let flow = cx.flow_type(left);
        let l_can_be_null = if is_null_lit {
            true
        } else {
            match flow.nn {
                Nn::NotNull => false,
                Nn::Nullable | Nn::Platform => true,
                Nn::Unknown => return,
            }
        };

        // When both sides can be `null`, Kotlin emits `UNSAFE_CAST_RELYING_ON_NULL` /
        // `SAFE_CAST_RELYING_ON_NULL` (or `USELESS_CAST`), not `CAST_NEVER_SUCCEEDS`.
        if l_can_be_null && r_can_be_null {
            return;
        }

        let l_is_nothing = matches!(&flow.ty, Ty::Class { fq, .. } if &**fq == "kotlin.Nothing");
        let r_is_nothing = matches!(&r_ty, Ty::Class { fq, .. } if &**fq == "kotlin.Nothing");

        // `Nothing` is a subtype of every type (cast is applicable).
        if l_is_nothing && !l_can_be_null {
            return;
        }
        // Casting any non-`Nothing` value to non-null `Nothing` can never succeed.
        if r_is_nothing && !r_can_be_null {
            out.node(f, n, format!("{} cast to {} cannot succeed.", f.text_str(left), f.text_str(right)));
            return;
        }
        // `null as NonNull` or `nonNull as Nothing?`: `as` -> `CAST_NEVER_SUCCEEDS`; `as?` -> `USELESS_CAST`.
        let null_nothing_mismatch =
            ((is_null_lit || (l_is_nothing && l_can_be_null)) && !r_can_be_null) || (!l_can_be_null && r_is_nothing && r_can_be_null);
        if null_nothing_mismatch {
            if !is_safe {
                out.node(f, n, format!("{} cast to {} cannot succeed.", f.text_str(left), f.text_str(right)));
            }
            return;
        }
        if is_null_lit {
            return;
        }

        let Ty::Class { fq: l_fq, .. } = &flow.ty else { return };
        let Ty::Class { fq: r_fq, .. } = &r_ty else { return };
        if l_fq == r_fq || &**l_fq == "kotlin.Any" || &**r_fq == "kotlin.Any" {
            return;
        }

        // Kotlin 2.x emits `NUMERIC_CAST_NEVER_SUCCEEDS_BUT_CAN_BE_REPLACED_WITH_TO_CALL`
        // (not `CAST_NEVER_SUCCEEDS`) when both operands are primitive/unsigned number types.
        if is_primitive_or_unsigned_number(l_fq) && is_primitive_or_unsigned_number(r_fq) {
            return;
        }

        let Some((l_is_class, l_is_final, l_builtin)) = class_shape(cx, l_fq) else { return };
        let Some((r_is_class, r_is_final, r_builtin)) = class_shape(cx, r_fq) else { return };

        // Kotlin FIR `shouldReportAsPerRules1`: at least one side is final, or both are concrete classes.
        if !(l_is_final || r_is_final || (l_is_class && r_is_class)) {
            return;
        }

        let l_nn = ty::with_null(flow.ty.clone(), Null::NotNull);
        let r_nn = ty::with_null(r_ty.clone(), Null::NotNull);

        // Kotlin `.kotlin_builtins` omits JVM-only marker interfaces (`java.io.Serializable`,
        // `Cloneable`, `Constable`/`ConstantDesc`) that boxed primitives, `String`, arrays, enums,
        // and `Throwable` implement on the JVM.
        if (is_jvm_builtin_interface(r_fq) && may_implement_jvm_builtin_interface(cx, l_fq, &l_nn, l_builtin))
            || (is_jvm_builtin_interface(l_fq) && may_implement_jvm_builtin_interface(cx, r_fq, &r_nn, r_builtin))
        {
            return;
        }

        // Both directions must be provably non-subtypes (`Err(())`, never `Ok(None)`).
        if cx.as_super(&l_nn, r_fq) != Err(()) || cx.as_super(&r_nn, l_fq) != Err(()) {
            return;
        }

        out.node(f, n, format!("{} cast to {} cannot succeed.", f.text_str(left), f.text_str(right)));
    }
}

#[cfg(test)]
mod tests {
    use crate::config::Config;
    use crate::engine::Engine;
    use crate::rules::detekt;
    use std::path::PathBuf;

    fn test_classpath() -> Vec<PathBuf> {
        let list = std::env::var_os("GREENLIGHT_TEST_CLASSPATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ci-libs/classpath.txt"));
        let Ok(text) = std::fs::read_to_string(&list) else { return Vec::new() };
        crate::paths::classpath_entries(&text).into_iter().map(PathBuf::from).filter(|p| p.exists()).collect()
    }

    fn run_unsafe_cast(tag: &str, src: &str, cp: Vec<PathBuf>) -> Vec<(u32, u32, String)> {
        let dir = std::env::temp_dir().join(format!("greenlight-unsafe-cast-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Test.kt"), src).unwrap();
        let mut cfg = Config::new(dir.clone());
        cfg.only = vec!["UnsafeCast".into()];
        cfg.lint_enabled = false;
        cfg.ktlint_enabled = false;
        if !cp.is_empty() {
            cfg.classpath = cp;
            cfg.classpath_given = true;
        }
        let run = Engine::new(cfg).run();
        let _ = std::fs::remove_dir_all(&dir);
        run.findings.into_iter().map(|f| (f.line, f.col, f.msg)).collect()
    }

    #[test]
    fn unsafe_cast_metadata_matches_detekt() {
        let (meta, imp) = detekt::known().into_iter().find(|(m, _)| m.id == "UnsafeCast").expect("UnsafeCast registered");
        assert!(imp);
        assert!(meta.default_active);
        assert_eq!(meta.set, "potential-bugs");
        assert!(meta.aliases.contains(&"UNCHECKED_CAST"));
    }

    #[test]
    fn reports_impossible_project_casts_without_external_classpath() {
        let code = r#"
interface I1
interface I2
open class OpenA
open class OpenB
class FinalA : I1
class FinalB

fun bad1(oa: OpenA) = oa as OpenB
fun bad2(fa: FinalA) = fa as I2
fun bad3(fa: FinalA) = fa as FinalB
fun bad4(fa: FinalA) = fa as? FinalB

fun good(oa: OpenA, fa: FinalA, faNull: FinalA?, i1: I1) {
    oa as I2
    i1 as I2
    fa as I1
    faNull as FinalB?
    faNull as? FinalB?
    @Suppress("CAST_NEVER_SUCCEEDS")
    fa as FinalB
}
"#;
        let got = run_unsafe_cast("proj", code, Vec::new());
        let msgs: Vec<&str> = got.iter().map(|(_, _, m)| m.as_str()).collect();
        assert_eq!(
            msgs,
            vec![
                "oa cast to OpenB cannot succeed.",
                "fa cast to I2 cannot succeed.",
                "fa cast to FinalB cannot succeed.",
                "fa cast to FinalB cannot succeed.",
            ],
            "got: {got:?}"
        );
    }

    #[test]
    fn reports_impossible_casts_with_stdlib_and_stays_silent_on_other_diagnostics() {
        let cp = test_classpath();
        if cp.is_empty() {
            return;
        }
        let code = r#"
interface I1
interface I2
open class OpenA
open class OpenB
class FinalA : I1
class FinalB

fun bad1(s: String) { println(s as Int) }
fun bad2(s: String) { println((s as? Int) ?: 0) }
fun bad3(sn: String?) { println(sn as Int) }
fun bad4(oa: OpenA) { println(oa as OpenB) }
fun bad5(fa: FinalA) { println(fa as I2) }
fun bad6(fa: FinalA) { println(fa as FinalB) }
fun bad7() { println(null as Int) }
fun bad8(a: Any) { if (a is String) println(a as Int) }

fun good(a: Any, s: String, sn: String?, oa: OpenA, i1: I1, n: Int) {
    println(a as Int)
    println((a as? Int) ?: 0)
    println(s as CharSequence)
    println(sn as Int?)
    println(sn as? Int?)
    println(null as? Int)
    println(oa as I2)
    println(i1 as I2)
    println(n as Long)
    println(s as java.io.Serializable)
    @Suppress("CAST_NEVER_SUCCEEDS")
    println(s as Int)
}
"#;
        let got = run_unsafe_cast("stdlib", code, cp);
        let msgs: Vec<&str> = got.iter().map(|(_, _, m)| m.as_str()).collect();
        assert_eq!(
            msgs,
            vec![
                "s cast to Int cannot succeed.",
                "s cast to Int cannot succeed.",
                "sn cast to Int cannot succeed.",
                "oa cast to OpenB cannot succeed.",
                "fa cast to I2 cannot succeed.",
                "fa cast to FinalB cannot succeed.",
                "null cast to Int cannot succeed.",
                "a cast to Int cannot succeed.",
            ],
            "got: {got:?}"
        );
    }
}
