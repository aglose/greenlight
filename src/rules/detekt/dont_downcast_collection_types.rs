//! detekt `DontDowncastCollectionTypes` (standard-library).
//!
//! detekt source: detekt-rules-standard-library/src/main/kotlin/dev/detekt/rules/standardlibrary/DontDowncastCollectionTypes.kt
//! Default options: {}

use crate::rules::prelude::*;
use crate::sem::ty::Ty;
use crate::sem::Sem;

pub const IMPLEMENTED: bool = true;

pub static META: RuleMeta = RuleMeta {
    id: "DontDowncastCollectionTypes",
    origin: Origin::Detekt,
    set: "standard-library",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

#[derive(Default)]
pub struct Rule;

fn is_forbidden_downcast(left_fq: &str, right_fq: &str) -> bool {
    match left_fq {
        "kotlin.collections.List" => matches!(right_fq, "kotlin.collections.MutableList" | "java.util.ArrayList"),
        "kotlin.collections.Set" => matches!(right_fq, "kotlin.collections.MutableSet" | "java.util.LinkedHashSet" | "java.util.HashSet"),
        "kotlin.collections.Map" => matches!(right_fq, "kotlin.collections.MutableMap" | "java.util.LinkedHashMap" | "java.util.HashMap"),
        _ => false,
    }
}

fn short_name(fq: &str) -> &str {
    fq.rsplit('.').next().unwrap_or(fq)
}

impl KtRule for Rule {
    fn meta(&self) -> &'static RuleMeta {
        &META
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::IsExpr, K::BinaryWithType]
    }

    fn sem_node(&self, cx: &mut Sem, n: u32, out: &mut Sink) {
        let f = cx.f;
        let Some(lhs) = f.tree.first_child(n) else { return };
        let Some(tr) = f.tree.child(n, K::TypeReference) else { return };
        let Some(right_fq) = cx.class_fq_of_ref(tr) else { return };
        if !matches!(
            right_fq.as_str(),
            "kotlin.collections.MutableList"
                | "java.util.ArrayList"
                | "kotlin.collections.MutableSet"
                | "java.util.LinkedHashSet"
                | "java.util.HashSet"
                | "kotlin.collections.MutableMap"
                | "java.util.LinkedHashMap"
                | "java.util.HashMap"
        ) {
            return;
        }
        let Ty::Class { fq: left_fq, .. } = cx.flow_type(lhs).ty else { return };
        if !is_forbidden_downcast(&left_fq, &right_fq) {
            return;
        }
        let left_short = short_name(&left_fq);
        let right_short = short_name(&right_fq);
        let mut msg = format!("Down-casting from type {left_short} to {right_short} is risky.");
        if right_short.starts_with("Mutable") {
            msg.push_str(&format!(" Use `to{right_short}()` instead."));
        }
        out.node(f, n, msg);
    }
}
