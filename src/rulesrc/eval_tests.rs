//! The evaluator's unit tests: one or more per `ir::Expr` variant over hand-built programs,
//! dispatch, host bridging, the visitor, stops and budgets. The conformance programs (outputs
//! from the real Kotlin runtime) are in `eval_conformance.rs`.

use super::*;
use crate::rulesrc::ir::{AugMode, Binding, ClassKind, ClassRef, EnumEntry, Field as IrField, FunKind, InitStep, LValue, LoopRef, Mods, Prop, RefTarget, SuperRef, Ty, VarRef, When, WhenBranch, WhenCond};
use crate::rulesrc::spec::{ApiGen, Budget, StopKind, BUDGETS};

#[path = "eval_test_build.rs"]
pub(crate) mod build;

#[path = "eval_conformance.rs"]
mod conformance;

use build::*;

fn ev(b: &B, e: ExprId, slots: u16) -> Value {
    match eval_expr(&b.p, e, slots) {
        Ok(v) => v,
        Err(s) => panic!("stopped: {}", s.message()),
    }
}

fn ev_stop(b: &B, e: ExprId, slots: u16) -> Stop {
    match eval_expr(&b.p, e, slots) {
        Ok(v) => panic!("no stop: {v:?}"),
        Err(s) => s,
    }
}

/// The value as Kotlin's `toString` prints it.
fn show(b: &B, e: ExprId, slots: u16) -> String {
    let p = &b.p;
    let mut i = Interp::new(p, ApiGen::V2, None).with_table(table());
    let v = i.eval_in_new_frame(e, slots).map_err(Interp::into_stop).unwrap_or_else(|s| panic!("stopped: {}", s.message()));
    i.to_kstring(&v).map_err(Interp::into_stop).unwrap_or_else(|s| panic!("stopped: {}", s.message())).to_string_lossy()
}

/// A `main` with these statements; what it prints and how it stops.
fn main_of(b: &mut B, slots: u16, body: &[ExprId]) -> (String, Option<Stop>) {
    let f = b.reserve();
    let blk = b.block(body);
    b.def(f, "main", FunKind::TopLevel, vec![], slots, blk);
    run(&b.p, f)
}

fn exception(s: &Option<Stop>) -> &'static str {
    match s.as_ref().map(|s| s.kind) {
        Some(StopKind::Exception(e)) => e,
        other => panic!("not an exception stop: {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------
// One test per Expr variant
// ---------------------------------------------------------------------------------------------

#[test]
fn expr_lit() {
    let mut b = B::new();
    let cases = [(b.int(-3), "-3"), (b.long(1 << 40), "1099511627776"), (b.dbl(2.5), "2.5"), (b.bool(true), "true"), (b.chr('x'), "x"), (b.s("é"), "é"), (b.null(), "null"), (b.unit(), "kotlin.Unit")];
    for (e, want) in cases {
        assert_eq!(show(&b, e, 0), want);
    }
}

#[test]
fn expr_template() {
    let mut b = B::new();
    let x = b.int(4);
    let n = b.null();
    let d = b.dbl(1e7);
    let t = b.tmpl(&[P::S("a"), P::E(x), P::S(" "), P::E(n), P::S(" "), P::E(d)]);
    assert_eq!(show(&b, t, 0), "a4 null 1.0E7");
    // A lone surrogate survives a template (UTF-16 strings).
    let hi = b.unit_char(0xD83D);
    let t2 = b.tmpl(&[P::S("x"), P::E(hi)]);
    let Value::Str(s) = ev(&b, t2, 0) else { panic!() };
    assert_eq!((s.len(), s.as_str()), (2, None));
}

#[test]
fn expr_local_let_and_assign() {
    let mut b = B::new();
    let one = b.int(1);
    let l = b.let_(0, one);
    let two = b.int(2);
    let a = b.set(0, two);
    let r = b.loc(0);
    let blk = b.block(&[l, a, r]);
    assert_eq!(show(&b, blk, 1), "2");
    // `var x` without initialiser, read before assignment: a stop (Kotlin's compiler forbids it).
    let decl = b.e(Expr::Let { slot: 0, init: None, delegated: false });
    let r = b.loc(0);
    let blk = b.block(&[decl, r]);
    assert_eq!(ev_stop(&b, blk, 1).kind, StopKind::Unsupported);
}

#[test]
fn expr_delegated_local_is_lazy_once() {
    let mut b = B::new();
    // val x by lazy { println("init"); 5 }; println("a"); println(x); println(x)
    let lam = b.reserve();
    let p = b.pr_s("init");
    let five = b.int(5);
    let body = b.block(&[p, five]);
    b.def(lam, "", FunKind::Lambda, vec![], 0, body);
    let l = b.lam(lam);
    let lz = b.top("lazy", &[l]);
    let decl = b.e(Expr::Let { slot: 0, init: Some(lz), delegated: true });
    let a = b.pr_s("a");
    let r1 = b.e(Expr::DelegatedLocal(VarRef { depth: 0, slot: 0 }));
    let p1 = b.pr(r1);
    let r2 = b.e(Expr::DelegatedLocal(VarRef { depth: 0, slot: 0 }));
    let p2 = b.pr(r2);
    let (out, stop) = main_of(&mut b, 1, &[decl, a, p1, p2]);
    assert!(stop.is_none());
    assert_eq!(out, "a\ninit\n5\n5\n");
}

#[test]
fn expr_destructure() {
    let mut b = B::new();
    // val (a, _, c) = Triple-like list [1, 2, 3]; val (k, v) = 1 to "x"
    let xs = [b.int(1), b.int(2), b.int(3)];
    let l = b.top("listOf", &xs);
    let d = b.e(Expr::Destructure { binding: Binding::Destructure(Box::new([Some(0), None, Some(1)])), init: l });
    let one = b.int(1);
    let x = b.s("x");
    let pair = b.m(one, "to", &[x]);
    let d2 = b.e(Expr::Destructure { binding: Binding::Destructure(Box::new([Some(2), Some(3)])), init: pair });
    let (a, c, k, v) = (b.loc(0), b.loc(1), b.loc(2), b.loc(3));
    let t = b.tmpl(&[P::E(a), P::E(c), P::E(k), P::E(v)]);
    let blk = b.block(&[d, d2, t]);
    assert_eq!(show(&b, blk, 4), "131x");
    // componentN beyond a list's size: IndexOutOfBoundsException.
    let one = b.int(1);
    let l = b.top("listOf", &[one]);
    let d = b.e(Expr::Destructure { binding: Binding::Destructure(Box::new([Some(0), Some(1)])), init: l });
    assert_eq!(ev_stop(&b, d, 2).kind, StopKind::Exception("IndexOutOfBoundsException"));
}

#[test]
fn expr_local_fun_is_recursive_and_sees_its_frame() {
    let mut b = B::new();
    // var n = 0; fun f(k: Int): Int = if (k == 0) n else { n += k; f(k - 1) }; f(3)
    let f = b.reserve();
    let k = b.loc(0);
    let z = b.int(0);
    let c = b.bin(BinOp::Eq, k, z);
    let n_up = b.up(1, 0);
    let k2 = b.loc(0);
    let add = b.aug(LValue::Local(VarRef { depth: 1, slot: 0 }), BinOp::Add, k2);
    let k3 = b.loc(0);
    let one = b.int(1);
    let km1 = b.bin(BinOp::Sub, k3, one);
    let rec = b.f(f, &[km1]);
    let els = b.block(&[add, rec]);
    let body = b.if_(c, n_up, Some(els));
    let kp = b.param("k", 0);
    b.def(f, "f", FunKind::Local, vec![kp], 1, body);
    let z = b.int(0);
    let decl_n = b.let_(0, z);
    let decl_f = b.e(Expr::LocalFun { slot: 1, fun: f });
    let three = b.int(3);
    let call = b.f(f, &[three]);
    // and through the slot: Invoke
    let fv = b.loc(1);
    let zero = b.int(0);
    let call2 = b.call(Callee::Invoke, Recv::Expr(fv), &[zero]);
    let t = b.tmpl(&[P::E(call), P::S("/"), P::E(call2)]);
    let blk = b.block(&[decl_n, decl_f, t]);
    assert_eq!(show(&b, blk, 2), "6/6");
}

#[test]
fn expr_aug_assign_both_modes() {
    let mut b = B::new();
    // var i = 10; i -= 3; i *= 2; val l = mutableListOf(1); l += 2 (plusAssign); "$i $l"
    let ten = b.int(10);
    let d = b.let_(0, ten);
    let three = b.int(3);
    let s1 = b.aug(LValue::Local(VarRef { depth: 0, slot: 0 }), BinOp::Sub, three);
    let two = b.int(2);
    let s2 = b.aug(LValue::Local(VarRef { depth: 0, slot: 0 }), BinOp::Mul, two);
    let one = b.int(1);
    let l = b.top("mutableListOf", &[one]);
    let dl = b.let_(1, l);
    let two = b.int(2);
    let s3 = b.e(Expr::AugAssign { target: LValue::Local(VarRef { depth: 0, slot: 1 }), op: BinOp::Add, value: two, mode: AugMode::Mutate });
    // A read-only list += x reassigns (`var l = listOf(); l += x` is `l = l + x`): plus is no
    // test row, so it is a precise stop rather than a guess.
    let (i, lv) = (b.loc(0), b.loc(1));
    let t = b.tmpl(&[P::E(i), P::S(" "), P::E(lv)]);
    let blk = b.block(&[d, s1, s2, dl, s3, t]);
    assert_eq!(show(&b, blk, 2), "14 [1, 2]");
}

#[test]
fn expr_inc_dec() {
    let mut b = B::new();
    let mx = b.int(i32::MAX);
    let d = b.let_(0, mx);
    let post = b.inc(LValue::Local(VarRef { depth: 0, slot: 0 }), 1, false);
    let pre = b.inc(LValue::Local(VarRef { depth: 0, slot: 0 }), -1, true);
    let c = b.chr('a');
    let dc = b.let_(1, c);
    let cinc = b.inc(LValue::Local(VarRef { depth: 0, slot: 1 }), 1, true);
    let t = b.tmpl(&[P::E(post), P::S(" "), P::E(pre), P::S(" "), P::E(cinc)]);
    let blk = b.block(&[d, dc, t]);
    assert_eq!(show(&b, blk, 2), "2147483647 2147483647 b");
}

#[test]
fn expr_this_field_get_and_props() {
    let mut b = B::new();
    // class C(val x: Int) { var y = x + 1; val z get() = y * 10; fun f() = this.y + field }
    let c = b.class("C", ClassKind::Class);
    let px = b.param("x", 0);
    b.cls(c).ctor_params = Box::new([px]);
    b.cls(c).ctor_frame = 1;
    b.ctor_val(c, "x", 0);
    let fy = b.field(c, "y", true);
    let x = b.loc(0);
    let one = b.int(1);
    let init = b.bin(BinOp::Add, x, one);
    b.init_step(c, InitStep::Field { field: fy, init });
    let g = b.reserve();
    let y = b.get_this("y");
    let ten = b.int(10);
    let body = b.bin(BinOp::Mul, y, ten);
    b.def(g, "<get-z>", FunKind::Getter, vec![], 0, body);
    b.fun_mut(g).owner = Some(c);
    let z = b.sym("z");
    b.add_prop(c, Prop { name: z, field: None, getter: Some(g), setter: None, delegated: false, mods: Mods::default() });
    let m = b.reserve();
    let th = b.this_(0);
    let fld = b.e(Expr::Field { this: ThisRef { depth: 0, slot: RecvSlot::Dispatch }, field: fy });
    let body = b.tmpl(&[P::E(th), P::S("?"), P::E(fld)]);
    b.method(c, m, "f", vec![], 0, body);
    let five = b.int(5);
    let o = b.call(Callee::Ctor(c), Recv::None, &[five]);
    let d = b.let_(0, o);
    let o1 = b.loc(0);
    let gz = b.get(o1, "z");
    let o2 = b.loc(0);
    let gx = b.get(o2, "x");
    let t = b.tmpl(&[P::E(gz), P::S(" "), P::E(gx)]);
    let blk = b.block(&[d, t]);
    assert_eq!(show(&b, blk, 1), "60 5");
    // `this` of an instance without toString: a stop (identity hash), not a made-up text.
    let o3 = b.loc(0);
    let call = b.m(o3, "f", &[]);
    let blk2 = b.block(&[d, call]);
    assert_eq!(ev_stop(&b, blk2, 1).kind, StopKind::Unsupported);
    // A safe property access on null is null; an unsafe one is a NullPointerException.
    let n = b.null();
    let sg = b.safe_get(n, "x");
    assert!(ev(&b, sg, 0).is_null());
    let n = b.null();
    let ug = b.get(n, "x");
    assert_eq!(ev_stop(&b, ug, 0).kind, StopKind::Exception("NullPointerException"));
}

#[test]
fn expr_global_is_initialised_once_on_first_read() {
    let mut b = B::new();
    let p = b.pr_s("init G");
    let seven = b.int(7);
    let init = b.block(&[p, seven]);
    let g = b.global("G", init, false);
    let a = b.pr_s("first");
    let r1 = b.e(Expr::Global(g));
    let p1 = b.pr(r1);
    let r2 = b.e(Expr::Global(g));
    let p2 = b.pr(r2);
    let (out, stop) = main_of(&mut b, 0, &[a, p1, p2]);
    assert!(stop.is_none());
    assert_eq!(out, "first\ninit G\n7\n7\n");
}

#[test]
fn a_global_read_while_an_earlier_one_of_its_file_initialises_stops() {
    let mut b = B::new();
    // val A = B + 1; val B = 2  (the JVM reads B's default, 0)
    let placeholder = b.int(0);
    let ga = b.global("A", placeholder, false);
    let two = b.int(2);
    b.line_bump(5);
    let gb = b.global("B", two, false);
    let rb = b.e(Expr::Global(gb));
    let one = b.int(1);
    let init = b.bin(BinOp::Add, rb, one);
    b.p.globals[ga as usize].init = Body::Expr(init);
    b.p.globals[ga as usize].pos.line = 1;
    let ra = b.e(Expr::Global(ga));
    let (_, stop) = main_of(&mut b, 0, &[ra]);
    assert_eq!(stop.map(|s| s.kind), Some(StopKind::Unsupported));
    // A const is inlined: no stop.
    b.p.globals[gb as usize].const_ = true;
    let ra = b.e(Expr::Global(ga));
    let pa = b.pr(ra);
    let (out, stop) = main_of(&mut b, 0, &[pa]);
    assert!(stop.is_none(), "{:?}", stop);
    assert_eq!(out, "3\n");
}

#[test]
fn expr_object_is_created_once() {
    let mut b = B::new();
    let o = b.class("O", ClassKind::Object);
    let p = b.pr_s("O init");
    b.init_step(o, InitStep::Block(p));
    let r1 = b.e(Expr::Object(o));
    let r2 = b.e(Expr::Object(o));
    let same = b.bin(BinOp::Same, r1, r2);
    let ps = b.pr(same);
    let (out, stop) = main_of(&mut b, 0, &[ps]);
    assert!(stop.is_none());
    assert_eq!(out, "O init\ntrue\n");
}

#[test]
fn expr_enum_entry() {
    let mut b = B::new();
    let e = b.class("E", ClassKind::Enum);
    let (a, c) = (b.sym("A"), b.sym("C"));
    b.cls(e).entries = Box::new([EnumEntry { name: a, args: Box::new([]), class: None }, EnumEntry { name: c, args: Box::new([]), class: None }]);
    let x = b.e(Expr::EnumEntry { class: e, ordinal: 1 });
    let n = b.get(x, "name");
    let x2 = b.e(Expr::EnumEntry { class: e, ordinal: 1 });
    let o = b.get(x2, "ordinal");
    let x3 = b.e(Expr::EnumEntry { class: e, ordinal: 0 });
    let t = b.tmpl(&[P::E(n), P::E(o), P::E(x3)]);
    assert_eq!(show(&b, t, 0), "C1A");
}

#[test]
fn expr_constant_and_static_members() {
    let mut b = B::new();
    let k = b.e(Expr::Constant(r("ANSWER")));
    assert_eq!(show(&b, k, 0), "42");
    let n = b.sym("ANSWER");
    let g = b.e(Expr::Get { recv: Recv::Static(HostClass::KtTokens), name: n, safe: false });
    assert_eq!(show(&b, g, 0), "42");
    let tw = b.sym("twice");
    let three = b.int(3);
    let c = b.call(Callee::Method(tw), Recv::Static(HostClass::KtPsiUtil), &[three]);
    assert_eq!(show(&b, c, 0), "6");
}

#[test]
fn expr_call_every_callee() {
    let mut b = B::new();
    // Fun with defaults and named args
    let f = b.reserve();
    let a = b.loc(0);
    let bb = b.loc(1);
    let body = b.tmpl(&[P::E(a), P::S("-"), P::E(bb)]);
    let pa = b.param("a", 0);
    let dflt = b.s("d");
    let pb = b.dparam("b", 1, dflt);
    b.def(f, "f", FunKind::TopLevel, vec![pa, pb], 2, body);
    let x = b.s("x");
    let c1 = b.f(f, &[x]);
    let y = b.s("y");
    let z = b.s("z");
    let c2 = b.call_named(Callee::Fun(f), Recv::None, &[(Some("b"), y), (Some("a"), z)]);
    // Ext: candidates by receiver type, most specific first
    let e_int = b.reserve();
    let s1 = b.s("int");
    b.def(e_int, "kind", FunKind::TopLevel, vec![], 0, s1);
    let int_ty = b.ty(ClassRef::Builtin(BuiltinClass::Int), false);
    b.fun_mut(e_int).receiver = Some(int_ty);
    let e_any = b.reserve();
    let s2 = b.s("any");
    b.def(e_any, "kind", FunKind::TopLevel, vec![], 0, s2);
    let any_ty = b.ty(ClassRef::Builtin(BuiltinClass::Any), true);
    b.fun_mut(e_any).receiver = Some(any_ty);
    let one = b.int(1);
    let c3 = b.call(Callee::Ext(Box::new([e_int, e_any])), Recv::Expr(one), &[]);
    let st = b.s("s");
    let c4 = b.call(Callee::Ext(Box::new([e_int, e_any])), Recv::Expr(st), &[]);
    // Builtin with a receiver (an extension row resolved statically)
    let two = b.int(2);
    let lst = b.top("listOf", &[two]);
    let c5 = b.call(Callee::Builtin(r("size")), Recv::Expr(lst), &[]);
    // Invoke a lambda value
    let lam = b.reserve();
    let p0 = b.loc(0);
    let ten = b.int(10);
    let lb = b.bin(BinOp::Mul, p0, ten);
    let lp = b.param("it", 0);
    b.def(lam, "", FunKind::Lambda, vec![lp], 1, lb);
    let lv = b.lam(lam);
    let four = b.int(4);
    let c6 = b.call(Callee::Invoke, Recv::Expr(lv), &[four]);
    let t = b.tmpl(&[P::E(c1), P::S(" "), P::E(c2), P::S(" "), P::E(c3), P::S(" "), P::E(c4), P::S(" "), P::E(c5), P::S(" "), P::E(c6)]);
    assert_eq!(show(&b, t, 0), "x-d z-y int any 1 40");
    // A safe call on null skips its arguments.
    let n = b.null();
    let boom = b.pr_s("evaluated");
    let sc = b.safe_m(n, "size", &[boom]);
    let (out, stop) = main_of(&mut b, 0, &[sc]);
    assert!(stop.is_none());
    assert_eq!(out, "");
}

#[test]
fn expr_lambda_captures_and_mutates() {
    let mut b = B::new();
    // var n = 0; listOf(1,2,3).forEach { n += it }; n
    let z = b.int(0);
    let d = b.let_(0, z);
    let lam = b.reserve();
    let it = b.loc(0);
    let body = b.aug(LValue::Local(VarRef { depth: 1, slot: 0 }), BinOp::Add, it);
    let p = b.param("it", 0);
    b.def(lam, "", FunKind::Lambda, vec![p], 1, body);
    let xs = [b.int(1), b.int(2), b.int(3)];
    let l = b.top("listOf", &xs);
    let lv = b.lam(lam);
    let fe = b.m(l, "forEach", &[lv]);
    let n = b.loc(0);
    let blk = b.block(&[d, fe, n]);
    assert_eq!(show(&b, blk, 1), "6");
}

#[test]
fn expr_callable_refs() {
    let mut b = B::new();
    let tw = b.reserve();
    let x = b.loc(0);
    let two = b.int(2);
    let body = b.bin(BinOp::Mul, x, two);
    let px = b.param("x", 0);
    b.def(tw, "twice", FunKind::TopLevel, vec![px], 1, body);
    let xs = [b.int(1), b.int(2)];
    let l = b.top("listOf", &xs);
    let rf = b.e(Expr::CallableRef(RefTarget::Fun(tw)));
    let m1 = b.m(l, "map", &[rf]);
    // String::length (unbound property reference), "ab"::length is bound
    let len = b.sym("length");
    let ys = [b.s("a"), b.s("bcd")];
    let l2 = b.top("listOf", &ys);
    let rl = b.e(Expr::CallableRef(RefTarget::Unbound { class: ClassRef::Builtin(BuiltinClass::String), name: len }));
    let m2 = b.m(l2, "map", &[rl]);
    let ab = b.s("ab");
    let bound = b.e(Expr::CallableRef(RefTarget::Bound { recv: ab, name: len }));
    let c3 = b.call(Callee::Invoke, Recv::Expr(bound), &[]);
    let lo = b.e(Expr::CallableRef(RefTarget::Builtin(r("listOf"))));
    let nine = b.int(9);
    let c4 = b.call(Callee::Invoke, Recv::Expr(lo), &[nine]);
    let t = b.tmpl(&[P::E(m1), P::E(m2), P::E(c3), P::E(c4)]);
    assert_eq!(show(&b, t, 0), "[2, 4][1, 3]2[9]");
    let k = b.e(Expr::CallableRef(RefTarget::Class(ClassRef::Builtin(BuiltinClass::String))));
    assert!(matches!(ev(&b, k, 0), Value::Class(ClassRef::Builtin(BuiltinClass::String))));
}

#[test]
fn expr_block_if() {
    let mut b = B::new();
    let empty = b.block(&[]);
    assert_eq!(show(&b, empty, 0), "kotlin.Unit");
    let t = b.bool(false);
    let one = b.int(1);
    let no_else = b.if_(t, one, None);
    assert_eq!(show(&b, no_else, 0), "kotlin.Unit");
    let t = b.bool(true);
    let (x, y) = (b.s("x"), b.s("y"));
    let i = b.if_(t, x, Some(y));
    assert_eq!(show(&b, i, 0), "x");
    let n = b.int(1);
    let (x, y) = (b.s("x"), b.s("y"));
    let bad = b.if_(n, x, Some(y));
    assert_eq!(ev_stop(&b, bad, 0).kind, StopKind::Unsupported);
}

#[test]
fn expr_when_with_subject_slot_and_guard() {
    let mut b = B::new();
    let subj = b.int(15);
    let ten = b.int(10);
    let g = b.loc(0);
    let guard = b.bin(BinOp::Gt, g, ten);
    let big = b.s("big");
    let small = b.s("small");
    let r1 = b.int(1);
    let r9 = b.int(9);
    let rng = b.bin(BinOp::RangeTo, r1, r9);
    let digit = b.s("digit");
    let w = When {
        subject: Some(subj),
        subject_slot: Some(0),
        branches: Box::new([
            WhenBranch { conds: Box::new([WhenCond::In { range: rng, negated: false }]), guard: None, body: digit },
            WhenBranch { conds: Box::new([WhenCond::Is { ty: Ty { class: ClassRef::Builtin(BuiltinClass::Int), nullable: false }, negated: false }]), guard: Some(guard), body: big },
        ]),
        els: Some(small),
    };
    let we = b.e(Expr::When(Box::new(w)));
    assert_eq!(show(&b, we, 1), "big");
    // No branch and no else: Unit.
    let w2 = When { subject: None, subject_slot: None, branches: Box::new([]), els: None };
    let we2 = b.e(Expr::When(Box::new(w2)));
    assert_eq!(show(&b, we2, 0), "kotlin.Unit");
}

#[test]
fn expr_for_while_break_continue() {
    let mut b = B::new();
    let main = b.reserve();
    // var s = ""; for (i in 1..10) { if (i == 3) continue; if (i == 6) break; s += i }
    // var k = 0; while (true) { k++; if (k > 2) break }; do { k-- } while (k > 0); "$s $k"
    let e = b.s("");
    let ds = b.let_(0, e);
    let i = b.loc(1);
    let three = b.int(3);
    let c3 = b.bin(BinOp::Eq, i, three);
    let cont = b.e(Expr::Continue(LoopRef { owner: main, id: 0 }));
    let if1 = b.if_(c3, cont, None);
    let i = b.loc(1);
    let six = b.int(6);
    let c6 = b.bin(BinOp::Eq, i, six);
    let brk = b.e(Expr::Break(LoopRef { owner: main, id: 0 }));
    let if2 = b.if_(c6, brk, None);
    let i = b.loc(1);
    let app = b.aug(LValue::Local(VarRef { depth: 0, slot: 0 }), BinOp::Add, i);
    let body = b.block(&[if1, if2, app]);
    let one = b.int(1);
    let ten = b.int(10);
    let rng = b.bin(BinOp::RangeTo, one, ten);
    let fl = b.e(Expr::For { binding: Binding::Slot(1), iter: rng, body, id: 0 });
    let z = b.int(0);
    let dk = b.let_(2, z);
    let inc = b.inc(LValue::Local(VarRef { depth: 0, slot: 2 }), 1, false);
    let k = b.loc(2);
    let two = b.int(2);
    let gt = b.bin(BinOp::Gt, k, two);
    let brk = b.e(Expr::Break(LoopRef { owner: main, id: 1 }));
    let if3 = b.if_(gt, brk, None);
    let wbody = b.block(&[inc, if3]);
    let t = b.bool(true);
    let wl = b.e(Expr::While { cond: t, body: wbody, do_while: false, id: 1 });
    let dec = b.inc(LValue::Local(VarRef { depth: 0, slot: 2 }), -1, false);
    let k = b.loc(2);
    let z = b.int(0);
    let gt0 = b.bin(BinOp::Gt, k, z);
    let dw = b.e(Expr::While { cond: gt0, body: dec, do_while: true, id: 2 });
    let (s, k) = (b.loc(0), b.loc(2));
    let t = b.tmpl(&[P::E(s), P::S(" "), P::E(k)]);
    let pr = b.pr(t);
    let blk = b.block(&[ds, fl, dk, wl, dw, pr]);
    b.def(main, "main", FunKind::TopLevel, vec![], 3, blk);
    let (out, stop) = run(&b.p, main);
    assert!(stop.is_none(), "{stop:?}");
    assert_eq!(out, "1245 0\n");
}

#[test]
fn expr_return_non_local_and_labelled() {
    let mut b = B::new();
    // fun find(xs): Int { xs.forEach { if (it > 1) return it }; return -1 }
    let find = b.reserve();
    let lam = b.reserve();
    let it = b.loc(0);
    let one = b.int(1);
    let gt = b.bin(BinOp::Gt, it, one);
    let it2 = b.loc(0);
    let r = b.ret(find, Some(it2));
    let body = b.if_(gt, r, None);
    let p = b.param("it", 0);
    b.def(lam, "", FunKind::Lambda, vec![p], 1, body);
    let xs = b.loc(0);
    let lv = b.lam(lam);
    let fe = b.m(xs, "forEach", &[lv]);
    let m1 = b.int(-1);
    let r2 = b.ret(find, Some(m1));
    let fb = b.block(&[fe, r2]);
    let px = b.param("xs", 0);
    b.def(find, "find", FunKind::TopLevel, vec![px], 1, fb);
    // return@map from a lambda
    let lam2 = b.reserve();
    let it = b.loc(0);
    let two = b.int(2);
    let eq = b.bin(BinOp::Eq, it, two);
    let z = b.int(0);
    let rl = b.ret_lambda(lam2, Some(z));
    let ifr = b.if_(eq, rl, None);
    let it = b.loc(0);
    let body2 = b.block(&[ifr, it]);
    let p = b.param("it", 0);
    b.def(lam2, "", FunKind::Lambda, vec![p], 1, body2);
    let xs = [b.int(1), b.int(2), b.int(3)];
    let l = b.top("listOf", &xs);
    let c = b.f(find, &[l]);
    let xs = [b.int(1), b.int(2), b.int(3)];
    let l2 = b.top("listOf", &xs);
    let lv2 = b.lam(lam2);
    let mapped = b.m(l2, "map", &[lv2]);
    let t = b.tmpl(&[P::E(c), P::S(" "), P::E(mapped)]);
    assert_eq!(show(&b, t, 0), "2 [1, 0, 3]");
}

#[test]
fn expr_throw_is_an_exception_stop_with_its_place() {
    let mut b = B::new();
    let msg = b.s("boom");
    let ex = b.top("IllegalStateException", &[msg]);
    let t = b.e(Expr::Throw(ex));
    let s = ev_stop(&b, t, 0);
    assert_eq!(s.kind, StopKind::Exception("IllegalStateException"));
    assert_eq!(s.detail, "boom");
    let at = s.at.clone().expect("a place");
    assert_eq!((at.file.as_str(), at.line), ("rules/src/main/kotlin/T.kt", b.p.pos(t).line));
    assert!(s.message().starts_with("IllegalStateException (boom) at rules/src/main/kotlin/T.kt:"), "{}", s.message());
}

#[test]
fn expr_binary_arithmetic_and_comparisons() {
    let mut b = B::new();
    let check = |b: &mut B, op: BinOp, l: Value, r: Value, want: &str| {
        let mk = |b: &mut B, v: &Value| match v {
            Value::Int(i) => b.int(*i),
            Value::Long(l) => b.long(*l),
            Value::Double(d) => b.dbl(*d),
            Value::Char(c) => b.unit_char(*c),
            Value::Str(s) => b.s(&s.to_string_lossy()),
            Value::Bool(x) => b.bool(*x),
            _ => b.null(),
        };
        let (le, re) = (mk(b, &l), mk(b, &r));
        let e = b.bin(op, le, re);
        assert_eq!(show(b, e, 0), want, "{l:?} {op:?} {r:?}");
    };
    use Value as V;
    check(&mut b, BinOp::Add, V::Int(i32::MAX), V::Int(1), "-2147483648");
    check(&mut b, BinOp::Div, V::Int(i32::MIN), V::Int(-1), "-2147483648");
    check(&mut b, BinOp::Rem, V::Int(-7), V::Int(2), "-1");
    check(&mut b, BinOp::Add, V::Int(1), V::Long(2), "3");
    check(&mut b, BinOp::Mul, V::Long(i64::MAX), V::Int(2), "-2");
    check(&mut b, BinOp::Div, V::Int(1), V::Double(4.0), "0.25");
    check(&mut b, BinOp::Rem, V::Double(5.5), V::Int(2), "1.5");
    check(&mut b, BinOp::Sub, V::Char(b'd' as u16), V::Char(b'a' as u16), "3");
    check(&mut b, BinOp::Add, V::Char(b'a' as u16), V::Int(2), "c");
    check(&mut b, BinOp::Add, V::str("n"), V::Double(1.0), "n1.0");
    check(&mut b, BinOp::Lt, V::Double(f64::NAN), V::Double(1.0), "false");
    check(&mut b, BinOp::Ge, V::Double(f64::NAN), V::Double(1.0), "false");
    check(&mut b, BinOp::Le, V::Int(2), V::Long(2), "true");
    check(&mut b, BinOp::Gt, V::str("b"), V::str("abc"), "true");
    check(&mut b, BinOp::Eq, V::Double(0.0), V::Double(-0.0), "true");
    check(&mut b, BinOp::Ne, V::str("a"), V::str("a"), "false");
    check(&mut b, BinOp::RangeUntil, V::Int(1), V::Int(i32::MIN), "1..0");
    check(&mut b, BinOp::NotSame, V::Int(5), V::Int(6), "true");
    check(&mut b, BinOp::Same, V::Int(5), V::Int(5), "true");
    // Division by zero and identity of equal strings stop.
    let (one, zero) = (b.int(1), b.int(0));
    let d = b.bin(BinOp::Div, one, zero);
    assert_eq!(ev_stop(&b, d, 0).kind, StopKind::Exception("ArithmeticException"));
    let (x, y) = (b.s("ab"), b.s("ab"));
    let same = b.bin(BinOp::Same, x, y);
    assert_eq!(ev_stop(&b, same, 0).kind, StopKind::Unsupported);
    let (x, y) = (b.int(1000), b.int(1000));
    let same = b.bin(BinOp::Same, x, y);
    assert_eq!(ev_stop(&b, same, 0).kind, StopKind::Unsupported);
    // An operator on a value without that member: a precise stop.
    let (l, r) = (b.bool(true), b.int(1));
    let bad = b.bin(BinOp::Add, l, r);
    assert_eq!(ev_stop(&b, bad, 0).kind, StopKind::Unsupported);
}

#[test]
fn expr_logic_short_circuits() {
    let mut b = B::new();
    let f = b.bool(false);
    let boom = b.e(Expr::Throw(f));
    let ff = b.bool(false);
    let and = b.and(ff, boom);
    let t = b.bool(true);
    let or = b.or(t, boom);
    let tm = b.tmpl(&[P::E(and), P::E(or)]);
    assert_eq!(show(&b, tm, 0), "falsetrue");
}

#[test]
fn expr_unary() {
    let mut b = B::new();
    let mn = b.int(i32::MIN);
    let neg = b.un(UnOp::Neg, mn);
    let t = b.bool(true);
    let not = b.un(UnOp::Not, t);
    let d = b.dbl(0.0);
    let nd = b.un(UnOp::Neg, d);
    let l = b.long(3);
    let pl = b.un(UnOp::Plus, l);
    let tm = b.tmpl(&[P::E(neg), P::S(" "), P::E(not), P::S(" "), P::E(nd), P::S(" "), P::E(pl)]);
    assert_eq!(show(&b, tm, 0), "-2147483648 false -0.0 3");
}

#[test]
fn expr_elvis_not_null_is_as() {
    let mut b = B::new();
    let n = b.null();
    let x = b.s("x");
    let el = b.elvis(n, x);
    let y = b.s("y");
    let z = b.s("z");
    let el2 = b.elvis(y, z);
    let s = b.s("s");
    let nn = b.e(Expr::NotNull(s));
    let five = b.int(5);
    let is_num = b.e(Expr::Is { e: five, ty: Ty { class: ClassRef::Builtin(BuiltinClass::Number), nullable: false }, negated: false });
    let n2 = b.null();
    let is_null = b.e(Expr::Is { e: n2, ty: Ty { class: ClassRef::Builtin(BuiltinClass::String), nullable: true }, negated: false });
    let s2 = b.s("q");
    let not_int = b.e(Expr::Is { e: s2, ty: Ty { class: ClassRef::Builtin(BuiltinClass::Int), nullable: false }, negated: true });
    let s3 = b.s("cs");
    let as_cs = b.e(Expr::As { e: s3, ty: Ty { class: ClassRef::Builtin(BuiltinClass::CharSequence), nullable: false }, safe: false });
    let one = b.int(1);
    let as_safe = b.e(Expr::As { e: one, ty: Ty { class: ClassRef::Builtin(BuiltinClass::String), nullable: false }, safe: true });
    let t = b.tmpl(&[P::E(el), P::E(el2), P::E(nn), P::E(is_num), P::E(is_null), P::E(not_int), P::E(as_cs), P::E(as_safe)]);
    assert_eq!(show(&b, t, 0), "xystruetruetruecsnull");
    let n = b.null();
    let nn = b.e(Expr::NotNull(n));
    assert_eq!(ev_stop(&b, nn, 0).kind, StopKind::Exception("NullPointerException"));
    let one = b.int(1);
    let bad = b.e(Expr::As { e: one, ty: Ty { class: ClassRef::Builtin(BuiltinClass::String), nullable: false }, safe: false });
    assert_eq!(ev_stop(&b, bad, 0).kind, StopKind::Exception("ClassCastException"));
    let n = b.null();
    let bad = b.e(Expr::As { e: n, ty: Ty { class: ClassRef::Builtin(BuiltinClass::String), nullable: false }, safe: false });
    assert_eq!(ev_stop(&b, bad, 0).kind, StopKind::Exception("NullPointerException"));
    // `is MutableList` is not answerable from the value (listOf is a MutableList on the JVM).
    let l = b.top("listOf", &[]);
    let ml = b.e(Expr::Is { e: l, ty: Ty { class: ClassRef::Builtin(BuiltinClass::MutableList), nullable: false }, negated: false });
    assert_eq!(ev_stop(&b, ml, 0).kind, StopKind::Unsupported);
}

#[test]
fn expr_index_get_and_set() {
    let mut b = B::new();
    let xs = [b.int(1), b.int(2)];
    let l = b.top("mutableListOf", &xs);
    let d = b.let_(0, l);
    let lv = b.loc(0);
    let one = b.int(1);
    let nine = b.int(9);
    let set = b.e(Expr::Assign { target: LValue::Index { recv: lv, index: Box::new([one]) }, value: nine });
    let lv = b.loc(0);
    let z = b.int(0);
    let inc = b.inc(LValue::Index { recv: lv, index: Box::new([z]) }, 1, false);
    let lv = b.loc(0);
    let one = b.int(1);
    let get = b.e(Expr::Index { recv: lv, index: Box::new([one]) });
    let s = b.s("hé");
    let one = b.int(1);
    let ch = b.e(Expr::Index { recv: s, index: Box::new([one]) });
    let lv = b.loc(0);
    let t = b.tmpl(&[P::E(get), P::E(ch), P::E(lv)]);
    let blk = b.block(&[d, set, inc, t]);
    assert_eq!(show(&b, blk, 1), "9é[2, 9]");
    let xs = [b.int(1)];
    let l = b.top("listOf", &xs);
    let five = b.int(5);
    let oob = b.e(Expr::Index { recv: l, index: Box::new([five]) });
    assert_eq!(ev_stop(&b, oob, 0).kind, StopKind::Exception("IndexOutOfBoundsException"));
    let s = b.s("ab");
    let m1 = b.int(-1);
    let soob = b.e(Expr::Index { recv: s, index: Box::new([m1]) });
    assert_eq!(ev_stop(&b, soob, 0).kind, StopKind::Exception("StringIndexOutOfBoundsException"));
    let xs = [b.int(1)];
    let l = b.top("listOf", &xs);
    let z = b.int(0);
    let one = b.int(1);
    let ro = b.e(Expr::Assign { target: LValue::Index { recv: l, index: Box::new([z]) }, value: one });
    assert_eq!(ev_stop(&b, ro, 0).kind, StopKind::Exception("UnsupportedOperationException"));
}

// ---------------------------------------------------------------------------------------------
// Classes, dispatch, host bridging
// ---------------------------------------------------------------------------------------------

/// `abstract class Base : Rule("base-id") { open fun msg() = "base"; fun go() = report(msg()) }`
/// `class R : Base() { override fun msg() = "derived ${super.msg()}" }`
fn rule_program(b: &mut B) -> (ClassId, ClassId) {
    let base = b.class("Base", ClassKind::Class);
    b.cls(base).mods.abstract_ = true;
    b.cls(base).superclass = Some(SuperRef::Host(HostClass::Rule));
    let id = b.s("base-id");
    let sa = b.args(&[id]);
    b.cls(base).super_args = sa;
    let msg = b.reserve();
    let s = b.s("base");
    b.method(base, msg, "msg", vec![], 0, s);
    b.fun_mut(msg).mods.open = true;
    let go = b.reserve();
    let th = b.this_(0);
    let m = b.m(th, "msg", &[]);
    let th2 = b.this_(0);
    let rep = b.m(th2, "report", &[m]);
    let blk = b.block(&[rep]);
    b.method(base, go, "go", vec![], 0, blk);
    let r = b.class("R", ClassKind::Class);
    b.cls(r).superclass = Some(SuperRef::Project(base));
    let over = b.reserve();
    let msym = b.sym("msg");
    let sup = b.call(Callee::Method(msym), Recv::Super { this: ThisRef { depth: 0, slot: RecvSlot::Dispatch }, qualifier: None }, &[]);
    let t = b.tmpl(&[P::S("derived "), P::E(sup)]);
    b.method(r, over, "msg", vec![], 0, t);
    b.fun_mut(over).mods.override_ = true;
    (base, r)
}

#[test]
fn host_base_virtual_dispatch_super_and_rows_of_the_base() {
    let mut b = B::new();
    let (_, r) = rule_program(&mut b);
    let mut i = Interp::new(&b.p, ApiGen::V2, None).with_table(table());
    let inst = i.construct(r, &[]).map_err(Interp::into_stop).unwrap();
    i.call_member(&inst, "go", &[]).map_err(Interp::into_stop).unwrap();
    let id = i.get_member(&inst, "ruleId").map_err(Interp::into_stop).unwrap();
    assert!(matches!(&id, Value::Str(s) if s.as_str() == Some("base-id")));
    let Value::Obj(o) = &inst else { panic!() };
    let base = o.base.borrow().clone().expect("the host constructor row set the base");
    let tb = base.as_any().downcast_ref::<TestBase>().unwrap();
    assert_eq!(*tb.reports.borrow(), vec!["derived base".to_string()]);
    // The project instance is a Rule, a Visitor, a Base and an Any; not a String.
    let is = |c: ClassRef| i.is_instance(&inst, &Ty { class: c, nullable: false });
    assert!(is(ClassRef::Host(HostClass::Rule)) && is(ClassRef::Host(HostClass::Visitor)) && is(ClassRef::Project(0)) && is(ClassRef::Builtin(BuiltinClass::Any)));
    assert!(!is(ClassRef::Builtin(BuiltinClass::String)) && !is(ClassRef::Host(HostClass::BaseRule)));
    // A refused row reached at run time stops.
    let e = i.call_member(&inst, "refusedThing", &[]);
    assert_eq!(e.err().map(|u| Interp::into_stop(u).kind), Some(StopKind::Unsupported));
    // So does a pending one: only a verified row runs, whatever admission decided.
    let e = i.call_member(&inst, "pendingThing", &[]).err().map(Interp::into_stop).expect("a stop");
    assert_eq!(e.kind, StopKind::Unsupported);
    assert!(e.message().contains("Any.pendingThing is not verified"), "{}", e.message());
}

#[test]
fn instantiate_passes_the_config_to_the_factory() {
    let mut b = B::new();
    let c = b.class("Cfg", ClassKind::Class);
    let p = b.param("config", 0);
    b.cls(c).ctor_params = Box::new([p]);
    b.cls(c).ctor_frame = 1;
    b.ctor_val(c, "config", 0);
    let entry = RuleEntry { class: c, factory: crate::rulesrc::ir::Factory::Ctor(c), visits: Box::new([]), hooks: Box::new([]), throws: None };
    let mut i = Interp::new(&b.p, ApiGen::V2, None).with_table(table());
    let inst = i.instantiate(&entry, Value::str("the config")).map_err(Interp::into_stop).unwrap();
    let v = i.get_member(&inst, "config").map_err(Interp::into_stop).unwrap();
    assert!(matches!(&v, Value::Str(s) if s.as_str() == Some("the config")));
    // A provider lambda as the factory.
    let f = b.reserve();
    let cfg = b.loc(0);
    let mk = b.call(Callee::Ctor(c), Recv::None, &[cfg]);
    let p = b.param("config", 0);
    b.def(f, "", FunKind::Lambda, vec![p], 1, mk);
    let entry = RuleEntry { class: c, factory: crate::rulesrc::ir::Factory::Fun(f), visits: Box::new([]), hooks: Box::new([]), throws: None };
    let mut i = Interp::new(&b.p, ApiGen::V2, None).with_table(table());
    let inst = i.instantiate(&entry, Value::Int(3)).map_err(Interp::into_stop).unwrap();
    assert!(matches!(i.get_member(&inst, "config"), Ok(Value::Int(3))));
}

#[test]
fn constructor_order_and_reads_before_initialisation() {
    let mut b = B::new();
    // open class A { init { println("A " + describe()) }; open fun describe() = "a" }
    // class Bc : A() { val x = "bx"; override fun describe() = x }   (reads x before it is set)
    let a = b.class("A", ClassKind::Class);
    let d = b.reserve();
    let s = b.s("a");
    b.method(a, d, "describe", vec![], 0, s);
    let th = b.this_(0);
    let call = b.m(th, "describe", &[]);
    let pre = b.s("A ");
    let cat = b.bin(BinOp::Add, pre, call);
    let p = b.pr(cat);
    b.init_step(a, InitStep::Block(p));
    let bc = b.class("Bc", ClassKind::Class);
    b.cls(bc).superclass = Some(SuperRef::Project(a));
    let fx = b.field(bc, "x", false);
    let bx = b.s("bx");
    b.init_step(bc, InitStep::Field { field: fx, init: bx });
    let o = b.reserve();
    let x = b.get_this("x");
    b.method(bc, o, "describe", vec![], 0, x);
    b.fun_mut(o).mods.override_ = true;
    let ca = b.call(Callee::Ctor(a), Recv::None, &[]);
    let cb = b.call(Callee::Ctor(bc), Recv::None, &[]);
    let (out, stop) = main_of(&mut b, 0, &[ca, cb]);
    assert_eq!(out, "A a\n");
    // The JVM would print "A null": the evaluator stops rather than guess the default value.
    assert_eq!(stop.map(|s| s.kind), Some(StopKind::Unsupported));
}

#[test]
fn lateinit_read_before_write_is_the_kotlin_exception() {
    let mut b = B::new();
    let c = b.class("H", ClassKind::Class);
    let n = b.sym("s");
    b.cls(c).fields = Box::new([IrField { name: n, mutable: true, lateinit: true }]);
    b.add_prop(c, Prop { name: n, field: Some(0), getter: None, setter: None, delegated: false, mods: Mods::default() });
    let o = b.call(Callee::Ctor(c), Recv::None, &[]);
    let g = b.get(o, "s");
    assert_eq!(ev_stop(&b, g, 0).kind, StopKind::Exception("UninitializedPropertyAccessException"));
}

#[test]
fn an_object_used_during_its_own_initialisation_stops() {
    let mut b = B::new();
    let o = b.class("O", ClassKind::Object);
    let me = b.e(Expr::Object(o));
    b.init_step(o, InitStep::Block(me));
    let r = b.e(Expr::Object(o));
    assert_eq!(ev_stop(&b, r, 0).kind, StopKind::Unsupported);
}

#[test]
fn implicit_receivers_pick_the_first_that_has_the_member() {
    let mut b = B::new();
    // "abc".apply { length }  inside a lambda with receiver: Recv::Implicit([ext this, dispatch])
    let lam = b.reserve();
    let len = b.sym("length");
    let g = b.e(Expr::Get { recv: Recv::Implicit(Box::new([ThisRef { depth: 0, slot: RecvSlot::Extension }])), name: len, safe: false });
    let p = b.pr(g);
    b.def(lam, "", FunKind::Lambda, vec![], 0, p);
    let s = b.s("abc");
    let lv = b.lam(lam);
    let ap = b.m(s, "apply", &[lv]);
    let (out, stop) = main_of(&mut b, 0, &[ap]);
    assert!(stop.is_none(), "{stop:?}");
    assert_eq!(out, "3\n");
}

#[test]
fn a_member_called_without_receiver_finds_the_enclosing_instance() {
    let mut b = B::new();
    // class C { fun a() = "A"; fun b() = listOf(1).map { a() } }
    let c = b.class("C", ClassKind::Class);
    let fa = b.reserve();
    let s = b.s("A");
    b.method(c, fa, "a", vec![], 0, s);
    let lam = b.reserve();
    let call = b.f(fa, &[]);
    let p = b.param("it", 0);
    b.def(lam, "", FunKind::Lambda, vec![p], 1, call);
    let fb = b.reserve();
    let one = b.int(1);
    let l = b.top("listOf", &[one]);
    let lv = b.lam(lam);
    let m = b.m(l, "map", &[lv]);
    b.method(c, fb, "b", vec![], 0, m);
    let o = b.call(Callee::Ctor(c), Recv::None, &[]);
    let call = b.m(o, "b", &[]);
    assert_eq!(show(&b, call, 0), "[A]");
}

#[test]
fn data_class_members_and_enum_statics() {
    let mut b = B::new();
    let d = b.class("D", ClassKind::Class);
    b.cls(d).data = true;
    let (pa, pb) = (b.param("a", 0), b.param("b", 1));
    b.cls(d).ctor_params = Box::new([pa, pb]);
    b.cls(d).ctor_frame = 2;
    b.ctor_val(d, "a", 0);
    b.ctor_val(d, "b", 1);
    let (one, s) = (b.int(1), b.s("x"));
    let o = b.call(Callee::Ctor(d), Recv::None, &[one, s]);
    let dl = b.let_(0, o);
    let ov = b.loc(0);
    let two = b.int(2);
    let copy = b.sym("copy");
    let cp = b.call_named(Callee::Method(copy), Recv::Expr(ov), &[(Some("a"), two)]);
    let ov2 = b.loc(0);
    let c2 = b.m(ov2, "component2", &[]);
    let ov3 = b.loc(0);
    let hc = b.m(ov3, "hashCode", &[]);
    let t = b.tmpl(&[P::E(cp), P::S(" "), P::E(c2), P::S(" "), P::E(hc)]);
    let blk = b.block(&[dl, t]);
    // Kotlin: D(a=2, b=x) x 31*1+"x".hashCode() = 31 + 120 = 151
    assert_eq!(show(&b, blk, 1), "D(a=2, b=x) x 151");
}

// ---------------------------------------------------------------------------------------------
// Closures and frames
// ---------------------------------------------------------------------------------------------

#[test]
fn a_loop_variable_captured_by_a_live_closure_stops_instead_of_sharing() {
    let mut b = B::new();
    // val fs = mutableListOf<() -> Int>(); for (i in 1..3) { val j = i; fs.add { j } }
    // Kotlin's closures would return 1, 2, 3; one frame slot would give 3, 3, 3.
    let main = b.reserve();
    let lam = b.reserve();
    let j = b.up(1, 2);
    b.def(lam, "", FunKind::Lambda, vec![], 0, j);
    let l = b.top("mutableListOf", &[]);
    let dfs = b.let_(0, l);
    let i = b.loc(1);
    let dj = b.let_(2, i);
    let fs = b.loc(0);
    let lv = b.lam(lam);
    let add = b.m(fs, "add", &[lv]);
    let body = b.block(&[dj, add]);
    let one = b.int(1);
    let three = b.int(3);
    let rng = b.bin(BinOp::RangeTo, one, three);
    let fl = b.e(Expr::For { binding: Binding::Slot(1), iter: rng, body, id: 0 });
    let blk = b.block(&[dfs, fl]);
    b.def(main, "main", FunKind::TopLevel, vec![], 3, blk);
    let (_, stop) = run(&b.p, main);
    assert_eq!(stop.map(|s| s.kind), Some(StopKind::Unsupported));
}

#[test]
fn closures_invoked_at_once_in_a_loop_do_not_stop() {
    let mut b = B::new();
    // var s = 0; for (i in 1..3) { val j = i * 10; listOf(1).forEach { s += j } }; s
    let main = b.reserve();
    let lam = b.reserve();
    let j = b.up(1, 2);
    let body = b.aug(LValue::Local(VarRef { depth: 1, slot: 0 }), BinOp::Add, j);
    let p = b.param("it", 0);
    b.def(lam, "", FunKind::Lambda, vec![p], 1, body);
    let z = b.int(0);
    let ds = b.let_(0, z);
    let i = b.loc(1);
    let ten = b.int(10);
    let ij = b.bin(BinOp::Mul, i, ten);
    let dj = b.let_(2, ij);
    let one = b.int(1);
    let l = b.top("listOf", &[one]);
    let lv = b.lam(lam);
    let fe = b.m(l, "forEach", &[lv]);
    let lb = b.block(&[dj, fe]);
    let one = b.int(1);
    let three = b.int(3);
    let rng = b.bin(BinOp::RangeTo, one, three);
    let fl = b.e(Expr::For { binding: Binding::Slot(1), iter: rng, body: lb, id: 0 });
    let s = b.loc(0);
    let p = b.pr(s);
    let blk = b.block(&[ds, fl, p]);
    b.def(main, "main", FunKind::TopLevel, vec![], 3, blk);
    let (out, stop) = run(&b.p, main);
    assert!(stop.is_none(), "{stop:?}");
    assert_eq!(out, "60\n");
}

#[test]
fn a_collection_resized_while_iterated_stops() {
    let mut b = B::new();
    let main = b.reserve();
    let one = b.int(1);
    let l = b.top("mutableListOf", &[one]);
    let d = b.let_(0, l);
    let lv = b.loc(0);
    let two = b.int(2);
    let add = b.m(lv, "add", &[two]);
    let lv = b.loc(0);
    let fl = b.e(Expr::For { binding: Binding::Slot(1), iter: lv, body: add, id: 0 });
    let blk = b.block(&[d, fl]);
    b.def(main, "main", FunKind::TopLevel, vec![], 2, blk);
    let (_, stop) = run(&b.p, main);
    assert_eq!(stop.map(|s| s.kind), Some(StopKind::Unsupported));
}

#[test]
fn for_over_a_lazy_sequence_pulls_one_element_at_a_time() {
    let mut b = B::new();
    // for (x in generateSequence(1) { println("next $it"); it * 2 }.takeWhile { it < 10 }) println(x)
    let main = b.reserve();
    let nx = b.reserve();
    let it = b.loc(0);
    let t = b.tmpl(&[P::S("next "), P::E(it)]);
    let p = b.pr(t);
    let it = b.loc(0);
    let two = b.int(2);
    let m = b.bin(BinOp::Mul, it, two);
    let body = b.block(&[p, m]);
    let pp = b.param("it", 0);
    b.def(nx, "", FunKind::Lambda, vec![pp], 1, body);
    let tw = b.reserve();
    let it = b.loc(0);
    let ten = b.int(10);
    let lt = b.bin(BinOp::Lt, it, ten);
    let pp = b.param("it", 0);
    b.def(tw, "", FunKind::Lambda, vec![pp], 1, lt);
    let one = b.int(1);
    let nl = b.lam(nx);
    let g = b.top("generateSequence", &[one, nl]);
    let twl = b.lam(tw);
    let s = b.m(g, "takeWhile", &[twl]);
    let x = b.loc(0);
    let px = b.pr(x);
    let fl = b.e(Expr::For { binding: Binding::Slot(0), iter: s, body: px, id: 0 });
    b.def(main, "main", FunKind::TopLevel, vec![], 1, fl);
    let (out, stop) = run(&b.p, main);
    assert!(stop.is_none(), "{stop:?}");
    assert_eq!(out, "1\nnext 1\n2\nnext 2\n4\nnext 4\n8\nnext 8\n");
}

// ---------------------------------------------------------------------------------------------
// Budgets
// ---------------------------------------------------------------------------------------------

#[test]
fn compiled_branches_share_operands_and_charge_only_the_taken_path() {
    let mut b = B::new();
    let yes = b.bool(true);
    let mut root = b.int(7);
    for _ in 0..10_000 {
        root = b.if_(yes, root, Some(root));
    }
    let code = Arc::new(Code::compile(&b.p));
    assert_eq!(code.entries.len(), 10_002);
    assert_eq!(code.ops.len(), 20_002);
    for steps in [20_000, 20_001] {
        let mut vm = Interp::compiled(&b.p, ApiGen::V2, None, code.clone())
            .with_budgets(Budgets { steps, ..BUDGETS });
        let result = vm.eval_in_new_frame(root, 0).map_err(Interp::into_stop);
        if steps == 20_000 {
            let stop = result.unwrap_err();
            assert_eq!(stop.kind, StopKind::Budget(Budget::Steps));
            assert_eq!(stop.at.unwrap().line, b.p.pos(1).line);
        } else {
            assert!(matches!(result, Ok(Value::Int(7))));
        }
    }
}

#[test]
fn an_endless_loop_spends_the_step_budget() {
    let mut b = B::new();
    let main = b.reserve();
    let t = b.bool(true);
    let u = b.unit();
    let w = b.e(Expr::While { cond: t, body: u, do_while: false, id: 0 });
    b.def(main, "main", FunKind::TopLevel, vec![], 0, w);
    let (_, stop) = run_with(&b.p, main, Budgets { steps: 10_000, ..BUDGETS });
    let s = stop.expect("a stop");
    assert_eq!(s.kind, StopKind::Budget(Budget::Steps));
    assert_eq!(s.at.map(|a| a.line).is_some(), true);
}

#[test]
fn unbounded_recursion_spends_the_depth_budget() {
    let mut b = B::new();
    let f = b.reserve();
    let n = b.loc(0);
    let one = b.int(1);
    let n1 = b.bin(BinOp::Add, n, one);
    let rec = b.f(f, &[n1]);
    let p = b.param("n", 0);
    b.def(f, "f", FunKind::TopLevel, vec![p], 1, rec);
    // fun g(n: Int): Long = if (n == 0) stackAddr() else g(n - 1)
    let g = b.reserve();
    let (n, z) = (b.loc(0), b.int(0));
    let c = b.bin(BinOp::Eq, n, z);
    let sp = b.top("stackAddr", &[]);
    let (n, one) = (b.loc(0), b.int(1));
    let n1 = b.bin(BinOp::Sub, n, one);
    let rec = b.f(g, &[n1]);
    let body = b.if_(c, sp, Some(rec));
    let p = b.param("n", 0);
    b.def(g, "g", FunKind::TopLevel, vec![p], 1, body);
    let main = b.reserve();
    let z = b.int(0);
    let c = b.f(f, &[z]);
    b.def(main, "main", FunKind::TopLevel, vec![], 0, c);
    // The default depth must fit an engine worker's 32 MiB stack with room to spare, in this
    // unoptimised build too: measure the native stack one Kotlin call costs, on such a thread.
    let p = std::sync::Arc::new(std::mem::take(&mut b.p));
    let h = std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(move || {
            let addr = |n: i32| {
                let mut i = Interp::new(&p, ApiGen::V2, None).with_table(table());
                match i.call_fun(g, [None, None], &[Value::Int(n)]) {
                    Ok(Value::Long(a)) => a,
                    Ok(v) => panic!("{v:?}"),
                    Err(u) => panic!("{}", Interp::into_stop(u).message()),
                }
            };
            let per_call = (addr(0) - addr(100)) / 100;
            let (_, stop) = run(&p, main);
            (per_call, stop.map(|s| s.kind))
        })
        .unwrap();
    let (per_call, stop) = h.join().unwrap();
    assert_eq!(stop, Some(StopKind::Budget(Budget::Depth)));
    eprintln!("native stack per Kotlin call: {per_call} bytes");
    assert!(per_call > 0 && per_call * BUDGETS.depth as i64 <= 24 << 20, "{per_call} bytes a call x {} calls", BUDGETS.depth);
}

#[test]
fn a_string_past_the_size_budget_stops() {
    let mut b = B::new();
    let main = b.reserve();
    // var s = "x"; while (true) s += s
    let x = b.s("x");
    let d = b.let_(0, x);
    let s = b.loc(0);
    let grow = b.aug(LValue::Local(VarRef { depth: 0, slot: 0 }), BinOp::Add, s);
    let t = b.bool(true);
    let w = b.e(Expr::While { cond: t, body: grow, do_while: false, id: 0 });
    let blk = b.block(&[d, w]);
    b.def(main, "main", FunKind::TopLevel, vec![], 1, blk);
    let (_, stop) = run_with(&b.p, main, Budgets { size: 1000, ..BUDGETS });
    assert_eq!(stop.map(|s| s.kind), Some(StopKind::Budget(Budget::Size)));
}

#[test]
fn deeply_nested_values_stop_instead_of_overflowing() {
    let mut b = B::new();
    let main = b.reserve();
    // val l = mutableListOf<Any>(); l.add(l); println(l)   (Java prints "(this Collection)")
    let l = b.top("mutableListOf", &[]);
    let d = b.let_(0, l);
    let (lv, lv2) = (b.loc(0), b.loc(0));
    let add = b.m(lv, "add", &[lv2]);
    let lv = b.loc(0);
    let p = b.pr(lv);
    let blk = b.block(&[d, add, p]);
    b.def(main, "main", FunKind::TopLevel, vec![], 1, blk);
    let (_, stop) = run(&b.p, main);
    assert_eq!(stop.map(|s| s.kind), Some(StopKind::Budget(Budget::Depth)));
}

#[test]
fn e0_entry_points_are_kept() {
    let p = Program::default();
    let mut i = Interp::new(&p, ApiGen::V2, None);
    let Err(u) = i.construct(0, &[]) else { panic!("constructed") };
    assert_eq!(Interp::into_stop(u).kind, StopKind::Unsupported);
    assert!(i.tick(BUDGETS.steps).is_ok());
    let Err(u) = i.tick(1) else { panic!("no budget stop") };
    assert_eq!(Interp::into_stop(u).kind, StopKind::Budget(Budget::Steps));
}

// ---------------------------------------------------------------------------------------------
// The visitor
// ---------------------------------------------------------------------------------------------

#[test]
fn the_walker_runs_overrides_and_super_reaches_the_default_body() {
    use crate::kotlin::{KtFile, KtWorkspace};
    use crate::rulesrc::psi::PsiView;
    let mut ws = KtWorkspace::default();
    let src = b"fun f() = g(1)\n";
    ws.parse(src);
    let f = KtFile::new("F.kt", src, &ws.lexed, &ws.tree);
    let view = PsiView::build(&f, ApiGen::V2);
    for call_super in [true, false] {
        let mut b = B::new();
        // class V : Rule() { var n = 0; override fun visitElement(e) { n++; if (call_super) super.visitElement(e) } }
        let v = b.class("V", ClassKind::Class);
        b.cls(v).superclass = Some(SuperRef::Host(HostClass::Rule));
        let fx = b.field(v, "n", true);
        let z = b.int(0);
        b.init_step(v, InitStep::Field { field: fx, init: z });
        let m = b.reserve();
        let inc = b.inc(LValue::Field { this: ThisRef { depth: 0, slot: RecvSlot::Dispatch }, field: fx }, 1, false);
        let ve = b.sym("visitElement");
        let e = b.loc(0);
        let sup = b.call(Callee::Method(ve), Recv::Super { this: ThisRef { depth: 0, slot: RecvSlot::Dispatch }, qualifier: None }, &[e]);
        let body = if call_super { b.block(&[inc, sup]) } else { b.block(&[inc]) };
        let pe = b.param("element", 0);
        b.method(v, m, "visitElement", vec![pe], 1, body);
        b.fun_mut(m).mods.override_ = true;
        let cx = FileCx { f: &f, view: &view };
        let mut i = Interp::new(&b.p, ApiGen::V2, Some(cx)).with_table(table());
        let inst = i.construct(v, &[]).map_err(Interp::into_stop).unwrap();
        // `file.accept(this)` through the PSI row, as a rule's `visit` does.
        i.call_member(&Value::Psi(view.root()), "accept", &[inst.clone()]).map_err(Interp::into_stop).unwrap();
        let n = i.get_member(&inst, "n").map_err(Interp::into_stop).unwrap();
        let want = if call_super { view.len() as i32 } else { 1 };
        assert!(matches!(n, Value::Int(k) if k == want), "{n:?} != {want}");
        assert!(i.steps() > 0);
    }
}

// ---------------------------------------------------------------------------------------------
// Values and the host interface
// ---------------------------------------------------------------------------------------------

#[test]
fn class_of_and_subtyping_of_builtin_values() {
    let p = Program::default();
    let i = Interp::new(&p, ApiGen::V2, None);
    let ty = |c: BuiltinClass| Ty { class: ClassRef::Builtin(c), nullable: false };
    assert!(i.is_instance(&Value::Int(1), &ty(BuiltinClass::Comparable)));
    assert!(i.is_instance(&Value::str("s"), &ty(BuiltinClass::CharSequence)));
    assert!(i.is_instance(&Value::mutable_list(vec![]), &ty(BuiltinClass::Iterable)));
    assert!(!i.is_instance(&Value::list(vec![]), &ty(BuiltinClass::Set)));
    assert!(!i.is_instance(&Value::Null, &ty(BuiltinClass::Any)));
    assert!(i.is_instance(&Value::Null, &Ty { class: ClassRef::Builtin(BuiltinClass::Any), nullable: true }));
    assert!(i.is_subclass(ClassRef::Host(HostClass::CorrectableCodeSmell), ClassRef::Host(HostClass::Finding)));
    assert_eq!(i.class_name(ClassRef::Builtin(BuiltinClass::String)), "String");
}

#[test]
fn sets_and_maps_keep_insertion_order_and_use_equals() {
    let p = Program::default();
    let mut i = Interp::new(&p, ApiGen::V2, None).with_table(table());
    let s = SetVal::of(&mut i, vec![Value::str("b"), Value::str("a"), Value::str("b"), Value::list(vec![Value::Int(1)]), Value::list(vec![Value::Int(1)])], true).map_err(Interp::into_stop).unwrap();
    assert_eq!(i.to_kstring(&s).map_err(Interp::into_stop).unwrap().as_str(), Some("[b, a, [1]]"));
    let m = MapVal::of(&mut i, vec![(Value::str("k"), Value::Int(1)), (Value::str("j"), Value::Int(2)), (Value::str("k"), Value::Int(3))], false).map_err(Interp::into_stop).unwrap();
    assert_eq!(i.to_kstring(&m).map_err(Interp::into_stop).unwrap().as_str(), Some("{k=3, j=2}"));
    let Value::Map(mc) = &m else { panic!() };
    assert!(matches!(MapVal::remove(mc, &mut i, &Value::str("k")), Ok(Some(Value::Int(3)))));
    assert_eq!(i.to_kstring(&m).map_err(Interp::into_stop).unwrap().as_str(), Some("{j=2}"));
    // Value hashes are Java's hashCode.
    assert_eq!(i.hash(&Value::str("hello")).map_err(Interp::into_stop).unwrap(), 99162322);
    assert_eq!(i.hash(&Value::list(vec![Value::Int(1), Value::Int(2)])).map_err(Interp::into_stop).unwrap(), 994);
}

#[test]
fn double_to_string_is_javas() {
    for (d, s) in [(1.0, "1.0"), (1e7, "1.0E7"), (9999999.0, "9999999.0"), (1e-3, "0.001"), (9.99e-4, "9.99E-4"), (1.0 / 3.0, "0.3333333333333333"), (-2.5e-10, "-2.5E-10"), (1e21, "1.0E21"), (123.456, "123.456"), (f64::MAX, "1.7976931348623157E308"), (f64::MIN_POSITIVE, "2.2250738585072014E-308"), (5e-324, "4.9E-324")] {
        assert_eq!(java_double_to_string(d), s, "{d:e}");
    }
}
