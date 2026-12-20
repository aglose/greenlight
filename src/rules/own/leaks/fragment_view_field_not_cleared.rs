//! A `Fragment` subclass holding a `View` or `ViewBinding` in a `var` property (not delegated),
//! assigned inside `onCreateView` or `onViewCreated`, and never cleared (`= null`) in
//! `onDestroyView`: a Fragment instance outlives its View when placed on the back stack, so
//! keeping a strong reference to the View or ViewBinding leaks the entire view hierarchy.
//!
//! Heuristic (`info`, off unless named). Silent for delegated properties (`by viewBinding(...)`),
//! `open`/`abstract` fragments, or when `onDestroyView` calls a project helper or clears the
//! field.

use crate::rules::own::prelude::*;
use crate::rules::psi;
use crate::sem::infer::Val;
use crate::sem::Local;

pub static META: RuleMeta = RuleMeta {
    id: "FragmentViewFieldNotCleared",
    origin: Origin::Greenlight,
    set: "leaks",
    default_active: false,
    severity: Severity::Info,
    default_excludes: &[],
    aliases: &[],
};

pub static REMEDY: Remedy = Remedy {
    summary: "A `Fragment` property holding a `View` or `ViewBinding` is assigned in view creation and never cleared in `onDestroyView`.",
    rationale: "When a `Fragment` moves to the back stack, its view hierarchy is destroyed while the `Fragment` instance stays alive. Retaining a `View` or `ViewBinding` in a field without clearing it to `null` in `onDestroyView` leaks the detached view tree and its `Context`.",
    how_to_fix: "Make the field nullable (`private var _binding: MyBinding? = null`) and set `_binding = null` in `onDestroyView()`, or use a lifecycle-aware view-binding property delegate.",
    before: "import android.os.Bundle\nimport android.view.View\nimport androidx.fragment.app.Fragment\n\nclass ProfileFragment : Fragment() {\n    private var headerView: View? = null\n\n    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {\n        headerView = view\n    }\n}\n",
    after: "import android.os.Bundle\nimport android.view.View\nimport androidx.fragment.app.Fragment\n\nclass ProfileFragment : Fragment() {\n    private var headerView: View? = null\n\n    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {\n        headerView = view\n    }\n\n    override fun onDestroyView() {\n        headerView = null\n        super.onDestroyView()\n    }\n}\n",
    autofix: Autofix::None,
    heuristic: true,
    options: &[],
};

static ISSUES: &[&RuleMeta] = &[&META];

const FRAGMENT: &str = "androidx.fragment.app.Fragment";
const VIEW: &str = "android.view.View";
const VIEW_BINDING: &str = "androidx.viewbinding.ViewBinding";

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn sem_kinds(&self) -> &'static [K] {
        &[K::Class]
    }

    fn sem_node(&self, cx: &mut Typed, n: u32, out: &mut Sink) {
        let f = cx.f;
        let tree = f.tree;
        if psi::is_interface(f, n) || psi::is_enum(f, n) || f.has_modifier(n, Soft::Abstract) || f.has_modifier(n, Soft::Open) {
            return;
        }
        // Fast gate: must have a supertype list.
        if tree.child(n, K::SuperTypeList).is_none() {
            return;
        }
        // Must have at least one non-delegated `var` property in its body.
        let props: Vec<u32> = psi::members(f, n)
            .filter(|&m| tree.k(m) == K::Property && f.own_token(m, T::Var).is_some() && tree.child(m, K::PropertyDelegate).is_none())
            .collect();
        if props.is_empty() {
            return;
        }
        // Check Fragment subtype.
        let Some(fq) = cx.sem.class_fq_of_node(n) else { return };
        let Some(supers) = ask::supertypes(cx, &fq) else { return };
        if !supers.iter().any(|s| s == FRAGMENT) {
            return;
        }
        // Find `onCreateView`, `onViewCreated`, and `onDestroyView`.
        let mut create_funs = Vec::new();
        let mut destroy_view = None;
        for m in psi::members(f, n) {
            if tree.k(m) != K::Fun || !f.has_modifier(m, Soft::Override) {
                continue;
            }
            match f.name(m).map(crate::sem::name_b) {
                Some(b"onCreateView" | b"onViewCreated") => create_funs.push(m),
                Some(b"onDestroyView") => destroy_view = Some(m),
                _ => {}
            }
        }
        if create_funs.is_empty() {
            return;
        }
        // If `onDestroyView` calls any helper method on `this` (other than `super.onDestroyView()`),
        // stay silent since that helper might clear the field.
        if let Some(dv) = destroy_view {
            if calls_unknown_or_self_helper(cx, dv) {
                return;
            }
        }
        for prop in props {
            let Some(tr) = psi::declared_type(f, prop) else { continue };
            let prop_ty = cx.sem.type_of_ref(tr);
            let is_view_or_binding = ask::is_subtype(cx, &prop_ty, VIEW) == Some(true) || ask::is_subtype(cx, &prop_ty, VIEW_BINDING) == Some(true);
            if !is_view_or_binding {
                continue;
            }
            let Some(prop_name) = f.name(prop).map(crate::sem::name_b) else { continue };
            // Must be assigned in `onCreateView` or `onViewCreated`.
            let assigned_in_create = create_funs.iter().any(|&fn_node| assigns_prop(cx, fn_node, prop, prop_name, false));
            if !assigned_in_create {
                continue;
            }
            // Check whether `onDestroyView` assigns `null` to it.
            let cleared = destroy_view.is_some_and(|dv| assigns_prop(cx, dv, prop, prop_name, true));
            if cleared {
                continue;
            }
            let name_str = String::from_utf8_lossy(prop_name);
            out.report(
                &META,
                prop,
                f.span(prop).0,
                format!("Fragment property `{name_str}` holds a `View`/`ViewBinding` assigned during view creation and is never cleared to `null` in `onDestroyView()`"),
            );
        }
    }
}

fn assigns_prop(cx: &mut Typed, fun_node: u32, prop: u32, prop_name: &[u8], require_null: bool) -> bool {
    let f = cx.f;
    let tree = f.tree;
    for x in fun_node..tree.end[fun_node as usize] {
        if tree.k(x) != K::Binary || !f.op(x).is_some_and(|o| o.kind == T::Eq) {
            continue;
        }
        let mut kids = tree.children(x).filter(|&c| tree.k(c) != K::OperationRef);
        let (Some(lhs), Some(rhs)) = (kids.next(), kids.next()) else { continue };
        let rhs_is_null = tree.k(pure::unparen(f, rhs)) == K::Null;
        if require_null && !rhs_is_null {
            continue;
        }
        // In `onCreateView`/`onViewCreated`, `v = null` does NOT retain a view!
        if !require_null && rhs_is_null {
            continue;
        }
        let lhs = pure::unparen(f, lhs);
        let name_node = match tree.k(lhs) {
            K::NameRef => lhs,
            K::DotQualified => {
                let Some(recv) = tree.first_child(lhs) else { continue };
                let Some(sel) = tree.last_child(lhs) else { continue };
                if tree.k(recv) != K::This || tree.k(sel) != K::NameRef {
                    continue;
                }
                sel
            }
            _ => continue,
        };
        if ident(f, name_node) != prop_name {
            continue;
        }
        // Verify it resolves to this class's property (not a local variable shadowing it).
        match cx.sem.resolve_value(name_node, f.text(name_node)) {
            Val::Local(Local::Var(d)) if d != prop => continue,
            _ => return true,
        }
    }
    false
}

fn calls_unknown_or_self_helper(cx: &mut Typed, dv: u32) -> bool {
    let f = cx.f;
    let tree = f.tree;
    for x in dv..tree.end[dv as usize] {
        if tree.k(x) != K::Call {
            continue;
        }
        // Allow `super.onDestroyView()`, but treat `this.helper()` as a self-helper call that
        // may clear the field!
        if let Some(q) = tree.parent_of(x).filter(|&q| tree.k(q) == K::DotQualified && tree.last_child(q) == Some(x)) {
            if tree.first_child(q).is_some_and(|r| tree.k(r) == K::Super) {
                continue;
            }
            if tree.first_child(q).is_some_and(|r| tree.k(pure::unparen(f, r)) == K::This) {
                return true;
            }
            // Calls on another receiver (e.g. `adapter.clear()`) can't clear a private/own field unless `this` is passed.
            if let Some(al) = tree.child(x, K::ValueArgumentList) {
                if (al..tree.end[al as usize]).any(|sub| tree.k(sub) == K::This) {
                    return true;
                }
            }
            continue;
        }
        // Unqualified call inside `onDestroyView` could be a helper on `this` that clears the field.
        let _ = cx;
        return true;
    }
    false
}
