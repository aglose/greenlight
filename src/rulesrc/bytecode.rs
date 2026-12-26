//! A module is compiled once, after lowering. Each expression has an entry point, including
//! defaults and initializers that can be called independently. A subexpression can be shared
//! by several parents. Never inline its instructions into its parents (exponential on a DAG).
//!
//! `Eval` leaves its result in the accumulator. A tail jump reuses the current evaluator
//! frame. Native operations keep their variable-length operands in the immutable IR arena.
//! Their arguments, receivers and callbacks enter the same bytecode by expression id.
use super::admit::{construct_of, construct_verified, Construct};
use super::ir::{BinOp, Expr, ExprId, FunId, Lit, Program, ReturnTarget, ThisRef, Ty, UnOp, VarRef};

#[derive(Debug, Default)]
pub(super) struct Code {
    pub entries: Vec<usize>,
    pub ops: Vec<Op>,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Op {
    Eval(ExprId),
    Jump(ExprId),
    Branch(ExprId, Option<ExprId>),
    ShortCircuit(bool),
    Boolean,
    Coalesce(ExprId),
    Const(Lit),
    Load(VarRef),
    This(ThisRef),
    Closure(FunId),
    Declare(u16),
    Binary(BinOp, ExprId),
    Unary(UnOp),
    NotNull,
    Is(Ty, bool),
    Cast(Ty, bool),
    Return(FunId),
    Throw,
    Native,
    Refuse(Construct),
}

impl Code {
    pub fn compile(p: &Program) -> Self {
        let mut ops = Vec::with_capacity(p.exprs.len());
        let mut entries = Vec::with_capacity(p.exprs.len());
        for node in &p.exprs {
            entries.push(ops.len());
            // Preserve the runtime refusal even for a program built outside admission.
            // A refused instruction in a skipped branch must not stop the rule.
            if let Some(c) = construct_of(p, &node.expr).filter(|&c| !construct_verified(c)) {
                ops.push(Op::Refuse(c));
                continue;
            }
            match &node.expr {
                Expr::Block(items) => match items.split_last() {
                    Some((&last, prefix)) => {
                        ops.extend(prefix.iter().copied().map(Op::Eval));
                        ops.push(Op::Jump(last));
                    }
                    None => ops.push(Op::Const(Lit::Unit)),
                },
                Expr::If { cond, then, els } => ops.extend([Op::Eval(*cond), Op::Branch(*then, *els)]),
                Expr::Logic { and, l, r } => ops.extend([Op::Eval(*l), Op::ShortCircuit(*and), Op::Eval(*r), Op::Boolean]),
                Expr::Elvis { l, r } => ops.extend([Op::Eval(*l), Op::Coalesce(*r)]),
                Expr::Lit(lit) => ops.push(Op::Const(*lit)),
                Expr::Local(v) => ops.push(Op::Load(*v)),
                Expr::This(t) => ops.push(Op::This(*t)),
                Expr::Lambda(f) => ops.push(Op::Closure(*f)),
                Expr::Let { slot, init, .. } => {
                    if let Some(e) = init { ops.push(Op::Eval(*e)); }
                    ops.push(Op::Declare(*slot));
                }
                Expr::Binary { op, l, r } => ops.extend([Op::Eval(*l), Op::Binary(*op, *r)]),
                Expr::Unary { op, e } => ops.extend([Op::Eval(*e), Op::Unary(*op)]),
                Expr::NotNull(e) => ops.extend([Op::Eval(*e), Op::NotNull]),
                Expr::Is { e, ty, negated } => ops.extend([Op::Eval(*e), Op::Is(*ty, *negated)]),
                Expr::As { e, ty, safe } => ops.extend([Op::Eval(*e), Op::Cast(*ty, *safe)]),
                Expr::Return { target: ReturnTarget::Fun(f) | ReturnTarget::Lambda(f), value } => {
                    if let Some(e) = value { ops.push(Op::Eval(*e)); }
                    ops.push(Op::Return(*f));
                }
                Expr::Throw(e) => ops.extend([Op::Eval(*e), Op::Throw]),
                Expr::Get { .. } | Expr::Call { .. } | Expr::When(_) | Expr::For { .. } | Expr::While { .. }
                | Expr::Break(_) | Expr::Continue(_) | Expr::Template(_) | Expr::DelegatedLocal(_)
                | Expr::Destructure { .. } | Expr::LocalFun { .. } | Expr::Assign { .. } | Expr::AugAssign { .. }
                | Expr::IncDec { .. } | Expr::Field { .. } | Expr::Global(_) | Expr::Object(_)
                | Expr::EnumEntry { .. } | Expr::Constant(_) | Expr::CallableRef(_) | Expr::Index { .. } => ops.push(Op::Native),
            }
        }
        Self { entries, ops }
    }
}
