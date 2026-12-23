//! Statements, blocks, conditions as statements, loops, `when`.
use super::emit::*;
use greenlight::kotlin::K;
use greenlight::rulesrc::admit;
use greenlight::rulesrc::ir::*;
use std::collections::HashMap;

pub enum Tail { Ret }
pub fn is_stmt(x: &Expr) -> bool { matches!(x, Expr::Let { .. } | Expr::Destructure { .. } | Expr::LocalFun { .. } | Expr::Assign { .. } | Expr::AugAssign { .. } | Expr::IncDec { .. } | Expr::For { .. } | Expr::While { .. }) }
enum C { Hit(String, Option<(String, String)>) }

impl<'a> Gen<'a> {
    pub fn tail(&mut self, x: ExprId, _k: &Tail, o: &mut String) -> Res<R> { let w = self.frames.last().and_then(|f| f.ret.clone()); self.put(x, w.as_ref(), true, o) }
    pub fn value(&mut self, x: ExprId, want: Option<&R>, o: &mut String) -> Res<R> { self.put(x, want, false, o) }
    pub fn closure_body(&mut self, b: ExprId, w: &R) -> Res<String> {
        let mut o = String::new(); if *w == R::Unit { self.stmt(b, &mut o); return Ok(format!("{{\n{o}}}")); }
        self.put(b, Some(w), true, &mut o)?; let t = o.trim().to_string();
        let one = match self.p.expr(b) { Expr::Block(v) => v.len() == 1, _ => true } && !t.starts_with("//") && !t.starts_with("let ");
        Ok(if one { t } else { format!("{{\n{t}\n}}") })
    }
    /// Does a value position need a joined type: probe the branches.
    fn joined(&mut self, bs: &[ExprId], want: Option<&R>, ret: bool, x: ExprId) -> Res<R> {
        if let Some(w) = want { return Ok(w.clone()); }
        let hint = self.known(x, O::O); let mut j = R::Never;
        for &b in bs { let (t, _) = self.probe(|g| { let mut o = String::new(); g.put(b, None, ret, &mut o) }); j = self.join(&j, &t?, hint.clone())?; }
        Ok(if j.has_borrow() { j.owned() } else { j })
    }
    /// `x` as the last thing of a block, its value the block's.
    pub fn put(&mut self, x: ExprId, want: Option<&R>, ret: bool, o: &mut String) -> Res<R> {
        let p = self.p;
        if want == Some(&R::Unit) && !matches!(p.expr(x), Expr::Block(_)) { self.stmt(x, o); return Ok(R::Unit); }
        match p.expr(x) {
            Expr::Block(v) => { let s = self.save(); let r = self.seq(v, Some((want, ret)), o); self.load(s); r }
            Expr::If { cond, then, els: Some(els) } => {
                let s = self.save();
                // Types first: each branch in its own narrowing.
                let j = match want { Some(w) => w.clone(), None => {
                    let hint = self.known(x, O::O);
                    let (a, _) = self.probe(|g| { g.cond(*cond, true); let mut o = String::new(); g.put(*then, None, ret, &mut o) }); let (b, _) = self.probe(|g| { g.cond(*cond, false); let mut o = String::new(); g.put(*els, None, ret, &mut o) });
                    let j = self.join(&a?, &b?, hint)?; if j.has_borrow() && !ret { j.owned() } else { j } } };
                let t = self.if_text(*cond, *then, Some(*els), &mut |g, b, o| g.put(b, Some(&j), ret, o).map(|_| ()))?; self.load(s);
                o.push_str(&t); o.push('\n'); Ok(j)
            }
            Expr::If { .. } => { self.stmt(x, o); Ok(R::Unit) }
            Expr::When(w) => {
                let mut bs: Vec<ExprId> = w.branches.iter().map(|b| b.body).collect(); bs.extend(w.els);
                let j = match want { Some(w) => w.clone(), None => { let s = self.save(); let mut j = R::Never; let hint = self.known(x, O::O); let mut ts = Vec::new(); let mut sink = String::new(); let ((), _) = self.probe(|g| { let _ = g.when_text(w, x, &mut sink, false, &mut |g, b, o| { let t = g.put(b, None, ret, o)?; ts.push(t.clone()); Ok(()) }); }); if ts.is_empty() { return Err("a when it cannot type".into()); } for t in ts { j = self.join(&j, &t, hint.clone())?; } self.load(s); if j.has_borrow() && !ret { j.owned() } else { j } } };
                if j == R::Unit { self.stmt(x, o); return Ok(R::Unit); }
                let s = self.save(); let r = self.when_text(w, x, o, false, &mut |g, b, o| g.put(b, Some(&j), ret, o).map(|_| ())); self.load(s); r?; Ok(j)
            }
            Expr::Return { target, value: Some(v) } if ret && self.here(*target) => self.put(*v, want, ret, o),
            Expr::Return { .. } | Expr::Throw(_) | Expr::Break(_) | Expr::Continue(_) => { let y = self.expr(x, None); o.push_str(&format!("{};\n", y.s)); Ok(R::Never) }
            y if is_stmt(y) => { self.stmt(x, o); Ok(R::Unit) }
            _ => { let y = self.expr(x, want); let y = if want.is_none() && y.tmp && y.t.has_borrow() { let t = y.t.owned(); self.coerce(y, &t)? } else { y }; if want.is_none() && y.place && !y.t.copy() { let t = y.t.owned(); let z = self.coerce(y, &t)?; o.push_str(&z.s); o.push('\n'); return Ok(t); } if let (true, Some(b)) = (o.is_empty() && matches!(p.expr(x), Expr::Call { .. }), y.s.strip_prefix("{\n").and_then(|s| s.strip_suffix("\n}"))) { o.push_str(b); o.push('\n'); return Ok(y.t); } o.push_str(&y.s); if y.t == R::Unit { o.push(';') } o.push('\n'); Ok(y.t) }
        }
    }
    fn here(&self, t: ReturnTarget) -> bool { let f = match t { ReturnTarget::Fun(f) | ReturnTarget::Lambda(f) => f }; self.frames.last().is_some_and(|x| x.fun == Some(f) && matches!(x.jump, Jump::Fun | Jump::Closure)) }
    pub fn seq(&mut self, v: &[ExprId], last: Option<(Option<&R>, bool)>, o: &mut String) -> Res<R> {
        for (i, &x) in v.iter().enumerate() {
            self.comments(x, o);
            let end = i + 1 == v.len();
            if let (true, Some((want, ret))) = (end, last) { let r = self.put(x, want, ret, o); self.trailing(x, o); return r; }
            // A guard: what follows knows its variables.
            if let Expr::If { cond, then, els: None } = self.p.expr(x) { if self.jumping(*then) && !end { let mut t = String::new(); let r = self.guard(*cond, *then, &v[i + 1..], last, &mut t, x)?; o.push_str(&t); return Ok(r); } }
            self.stmt(x, o); self.trailing(x, o);
        }
        Ok(R::Unit)
    }
    fn jumping(&self, x: ExprId) -> bool { match self.p.expr(x) { Expr::Return { .. } | Expr::Throw(_) | Expr::Break(_) | Expr::Continue(_) => true, Expr::Block(v) => v.last().is_some_and(|&x| self.jumping(x)), Expr::If { then, els: Some(e), .. } => self.jumping(*then) && self.jumping(*e), _ => false } }
    /// `if (a || b) return` before more statements: `let … else` for what `a` and `b` say of variables.
    fn guard(&mut self, cond: ExprId, then: ExprId, rest: &[ExprId], last: Option<(Option<&R>, bool)>, o: &mut String, x: ExprId) -> Res<R> {
        let mut ds = Vec::new(); self.flat_or(cond, &mut ds);
        let j = self.jump_block(then);
        let mut parts: Vec<C> = Vec::new();
        for d in ds { for (plain, b) in self.cond(d, false) { parts.push(match b { Some((n, l)) => { let neg = plain; let pos = l; C::Hit(neg_of(&neg), Some((n, pos))) } None => C::Hit(neg_text(&plain), None) }) } }
        let mut r = String::new(); self.trailing(x, &mut r); let t = self.seq(rest, last, &mut r)?;
        let mut out: Vec<String> = Vec::new(); let mut after = r.clone(); let mut group: Vec<String> = Vec::new();
        for c in parts.into_iter().rev() { let C::Hit(neg, b) = c; match b { Some((n, l)) if word(&after, &n) || group.iter().any(|g| word(g, &n)) => { flush(&mut group, &mut out, &j); out.push(format!("{l} else {j};\n")); after.push_str(&l); } _ => { after.push_str(&neg); group.push(neg) } } }
        flush(&mut group, &mut out, &j); out.reverse(); for s in out { o.push_str(&s) } o.push_str(&r); Ok(t)
    }
    fn flat_or(&self, x: ExprId, out: &mut Vec<ExprId>) { match self.p.expr(x) { Expr::Logic { and: false, l, r } => { self.flat_or(*l, out); self.flat_or(*r, out) } _ => out.push(x) } }
    fn if_text(&mut self, cond: ExprId, then: ExprId, els: Option<ExprId>, f: &mut dyn FnMut(&mut Self, ExprId, &mut String) -> Res<()>) -> Res<String> {
        let s = self.save();
        // `if (x == null) a else b`: the variable is there in `b`.
        let neg = els.is_some() && !self.has_fact(cond, true) && self.has_fact(cond, false);
        let (a, b) = if neg { (els.unwrap(), Some(then)) } else { (then, els) };
        let c = self.cond(cond, !neg); let mut t = String::new(); f(self, a, &mut t)?; self.load(s.clone());
        let ct = Self::cond_text(&c, &t); 
        let mut out = format!("if {ct} {{\n{t}}}");
        if let Some(b) = b {
            if !neg { self.cond(cond, false); }
            let mut t = String::new(); f(self, b, &mut t)?; self.load(s);
            if matches!(self.p.expr(b), Expr::If { .. }) && t.starts_with("if ") { out.push_str(&format!(" else {}", t.trim_end())) } else if !t.trim().is_empty() { out.push_str(&format!(" else {{\n{t}}}")) }
        }
        Ok(out)
    }
    fn has_fact(&mut self, x: ExprId, positive: bool) -> bool { self.probe(|g| g.cond(x, positive).iter().any(|c| c.1.is_some())).0 }

    /// A `when`; `f` prints a branch's body.
    fn when_text(&mut self, w: &When, x: ExprId, o: &mut String, stmt: bool, f: &mut dyn FnMut(&mut Self, ExprId, &mut String) -> Res<()>) -> Res<()> {
        let p = self.p; if w.branches.iter().any(|b| b.guard.is_some()) { return Err("a guard in a when".into()); }
        let mut subj: Option<E> = None; let mut at = None; let mut pre = String::new();
        if let Some(s) = w.subject {
            let y = self.expr0(s, None)?;
            if let Some(slot) = w.subject_slot { let n = self.subject_name(x).unwrap_or("subject".into()); let n = self.fresh(&n); pre = format!("let {n} = {};\n", y.s); let i = self.frames.len() - 1; let v = Var { name: n.clone(), t: y.t.clone() }; self.frames[i].vars.insert(slot, v.clone()); at = Some((i, Some(slot), v)); subj = Some(e(n, y.t).at()); }
            else if let Some(a) = self.narrow(s) { subj = Some(y); at = Some(a) } else { subj = Some(y) }
        }
        let lits = |b: &WhenBranch| b.conds.iter().all(|c| match c { WhenCond::Value(v) => matches!(p.expr(*v), Expr::Lit(Lit::Str(_) | Lit::Int(_) | Lit::Null | Lit::Bool(_)) | Expr::EnumEntry { .. }), _ => false });
        if let (Some(s), true) = (&subj, w.branches.iter().all(lits)) {
            let (scr, some) = match &s.t { R::Str(O::O) => (format!("{}.as_str()", s.r()), false), R::Opt(i) if **i == R::Str(O::O) => (format!("{}.as_deref()", s.r()), true), R::Opt(_) => (s.s.clone(), true), _ => (s.s.clone(), false) };
            if matches!(s.t.inner(), R::Str(_) | R::Int | R::Proj(_) | R::Bool) {
                let mut out = format!("{pre}match {scr} {{\n"); let mut all = Vec::new();
                for b in w.branches.iter() {
                    let mut ps = Vec::new(); for c in b.conds.iter() { let WhenCond::Value(v) = c else { unreachable!() }; let y = self.expr0(*v, None)?; ps.push(if y.t == R::Null { "None".into() } else { let l = if matches!(y.t, R::Str(_)) && !y.s.starts_with('r') { y.s.clone() } else { y.s.clone() }; if some { format!("Some({l})") } else { l } }) }
                    all.extend(ps.clone()); let mut t = String::new(); let sv = self.save(); f(self, b.body, &mut t)?; self.load(sv); out.push_str(&arm(&ps.join(" | "), &t, stmt));
                }
                match w.els { Some(b) => { let mut t = String::new(); f(self, b, &mut t)?; out.push_str(&arm("_", &t, stmt)) } None => { let full = match &s.t { R::Proj(c) => p.classes[*c as usize].entries.len() == all.len(), R::Bool => all.len() == 2, _ => false }; if !full { if stmt { out.push_str("_ => {}\n") } else { return Err("a when without else".into()) } } } }
                out.push_str("}\n"); if pre.is_empty() || stmt { o.push_str(&out) } else { o.push_str(&out) } return Ok(());
            }
        }
        // An if chain.
        if let (Some(s), None) = (&mut subj, &at) { if !ident(&s.s) { let n = "subject".to_string(); let b = s.place && !s.t.copy(); pre = format!("let {n} = {}{};\n", if b { "&" } else { "" }, s.s); let mut y = e(n, if b && s.t == R::Str(O::O) { R::Str(O::B) } else { s.t.clone() }).at(); y.place = true; *s = y; } }
        o.push_str(&pre); let base = self.save(); let mut first = true;
        for b in w.branches.iter() {
            let s = self.save(); let mut c: Vec<(String, Option<(String, String)>)> = Vec::new();
            if subj.is_none() { let [WhenCond::Value(v)] = &b.conds[..] else { let mut q = Vec::new(); for k in b.conds.iter() { let WhenCond::Value(v) = k else { return Err("a when it cannot read".into()) }; q.push(self.expr(*v, Some(&R::Bool)).s) } let mut t = String::new(); f(self, b.body, &mut t)?; o.push_str(&format!("{}if {} {{\n{t}}}", if first { "" } else { " else " }, q.join(" || "))); first = false; continue }; c = self.cond(*v, true); }
            else {
                let s = subj.clone().unwrap();
                if let ([WhenCond::Is { ty: Ty { class: ClassRef::Psi(k), nullable: false }, negated: false }], Some(a), R::Node(_)) = (&b.conds[..], &at, s.t.inner()) {
                    let k = self.cname(*k); let n = a.2.name.clone(); let opt = matches!(s.t, R::Opt(_));
                    c.push((if opt { format!("{n}.is_some_and(|it| it.is::<{k}>())") } else { format!("{n}.is::<{k}>()") }, Some((n.clone(), format!("let Some({n}) = {n}{}", if opt { format!(".and_then(|it| it.as_::<{k}>())") } else { format!(".as_::<{k}>()") }))))); self.rebind(a.clone(), node(&k));
                } else {
                    let mut q = Vec::new();
                    for k in b.conds.iter() { q.push(match k {
                        WhenCond::Is { ty, negated } => { let ClassRef::Psi(k) = ty.class else { return Err("`is` of a class that is not PSI".into()) }; let k = k.name(); let t = match &s.t { R::Opt(_) => format!("{}.is_some_and(|it| it.is::<{k}>())", s.r()), R::Node(_) => format!("{}.is::<{k}>()", s.r()), t => return Err(format!("`is` on {}", self.rs(t, ""))) }; if *negated { format!("!{t}") } else { t } }
                        WhenCond::Value(v) => { let v = self.expr0(*v, None)?; let y = self.equal(s.clone(), v)?; y.s }
                        WhenCond::In { range, negated } => { let r = self.expr0(*range, None)?; let y = self.contains(r, s.clone())?; if *negated { self.not(y).s } else { y.s } }
                    }) }
                    c.push((q.join(" || "), None));
                }
            }
            let mut t = String::new(); f(self, b.body, &mut t)?; self.load(s);
            o.push_str(&format!("{}if {} {{\n{t}}}", if first { "" } else { " else " }, Self::cond_text(&c, &t))); first = false;
        }
        self.load(base);
        match w.els { Some(b) => { let mut t = String::new(); f(self, b, &mut t)?; if first { o.push_str(&t) } else if !(stmt && t.trim().is_empty()) { o.push_str(&format!(" else {{\n{t}}}")) } } None if !stmt => return Err("a when without else".into()), None => {} }
        o.push('\n'); Ok(())
    }
    fn subject_name(&self, x: ExprId) -> Option<String> { let (f, n) = self.lo.nodes[x as usize]; let k = &self.kfs[f as usize]; let t = k.tree; t.descendants(n).find(|&c| t.k(c) == K::Property).and_then(|c| k.name(c)).map(|s| String::from_utf8_lossy(s).into_owned()) }

    pub fn stmt(&mut self, x: ExprId, o: &mut String) {
        let (h, len) = (self.holes.len(), o.len()); let s = self.save();
        if let Err(why) = self.stmt0(x, o) { self.holes.truncate(h); o.truncate(len); self.load(s); let y = self.hole(x, why); o.push_str(&format!("{};\n", y.s)); if let Expr::Let { slot, .. } = self.p.expr(x) { let i = self.frames.len() - 1; self.frames[i].vars.insert(*slot, Var { name: "todo_convert!(\"see its declaration\", \"\")".into(), t: R::Never }); } }
    }
    fn declared(&self, x: ExprId) -> Option<Res<R>> { let (f, n) = self.lo.nodes[x as usize]; let t = self.kfs[f as usize].tree; let d = if t.k(n) == K::Property { n } else { return None }; let r = t.child(d, K::TypeReference)?; Some(self.type_ref(f, r, O::O)) }
    fn local_name(&self, x: ExprId) -> String { let (f, n) = self.lo.nodes[x as usize]; self.kfs[f as usize].name(n).map(|s| String::from_utf8_lossy(s).into_owned()).unwrap_or("x".into()) }
    fn stmt0(&mut self, x: ExprId, o: &mut String) -> Res<()> {
        let p = self.p; let me = self.frames.len() - 1; let fun = self.frames[me].fun;
        match p.expr(x) {
            Expr::Block(v) => { let s = self.save(); let r = self.seq(v, None, o); self.load(s); r.map(|_| ()) }
            Expr::Let { delegated: true, .. } => Err("a delegated local".into()),
            Expr::Let { slot, init, .. } => {
                let n = self.fresh(&self.local_name(x)); let key = fun.map(|f| (f, *slot)); let var = key.is_some_and(|k| self.assigned.contains(&k)); let muts = var || key.is_some_and(|k| self.mutated.contains(&k));
                let decl = match self.declared(x) { Some(t) => Some(t?), None => None };
                let Some(i) = init else { let t = decl.ok_or("a variable without a type")?; o.push_str(&format!("let {}{n}: {};\n", if muts { "mut " } else { "" }, self.rs(&t, ""))); self.frames[me].vars.insert(*slot, Var { name: n, t }); return Ok(()); };
                let i = *i;
                // `val x = a ?: return`
                if let Expr::Elvis { l, r } = p.expr(i) { if self.leaves_now(*r) {
                    let a = self.expr0(*l, None)?;
                    if let R::Opt(t) = a.t.clone() {
                        let a = self.hold(a); let t2 = a.t.inner().clone(); let _ = t;
                        let t2 = if var { t2.owned() } else { t2 };
                        if self.question(*r) { o.push_str(&format!("let {}{n} = {}?;\n", if muts { "mut " } else { "" }, a.r())); } else { let j = self.jump_block(*r); o.push_str(&format!("let Some({}{n}) = {} else {j};\n", if muts && decl.as_ref().is_none_or(|d| *d == t2) { "mut " } else { "" }, if a.s.ends_with('}') { format!("({})", a.s) } else { a.s.clone() })); }
                        let mut v = Var { name: n, t: t2 }; if let Some(d) = &decl { if *d != v.t { let y = self.coerce(e(v.name.clone(), v.t.clone()).at(), d)?; o.push_str(&format!("let {}{} = {};\n", if muts { "mut " } else { "" }, v.name, y.s)); v.t = d.clone(); } }
                        self.frames[me].vars.insert(*slot, v); return Ok(());
                    }
                } }
                let want = decl.clone();
                let y = match &want { Some(w) if !matches!(w, R::Str(_)) || var => self.expr(i, Some(w)), _ => self.expr(i, None) };
                if y.t == R::Unit { return Err("a variable of Unit".into()); }
                if let R::Fn(..) = y.t { return Err("a function in a variable".into()); }
                if muts && !var && y.place { return Err("a second name for a mutable collection".into()); }
                let y = if var { let w = decl.clone().unwrap_or_else(|| { let t = self.stored(y.t.clone(), Some(i)); let k = self.known(i, O::O); match (&t, k) { (R::Node(_), Some(k @ R::Opt(_))) => k, _ => t } }); if y.t == R::Never { y } else { self.coerce(y, &w)? } } else { y };
                let y = self.hold(y); let ann = matches!(y.s.as_str(), "Vec::new()" | "LinkedSet::new()" | "LinkedMap::default()" | "None") || (var && y.s.contains("None"));
                let t = if format!("{:?}", y.t).contains("Open") || y.t == R::Null { self.stored(y.t.clone(), Some(i)) } else { y.t.clone() };
                if ann && format!("{t:?}").contains("Open") { return Err("an empty collection of unknown type".into()); }
                o.push_str(&format!("let {}{n}{} = {};\n", if muts { "mut " } else { "" }, if ann { format!(": {}", self.rs(&t, "")) } else { String::new() }, y.s));
                self.frames[me].vars.insert(*slot, Var { name: n, t }); Ok(())
            }
            Expr::Destructure { binding, init } => {
                let y = self.expr(*init, None); let (f, n) = self.lo.nodes[x as usize]; let t = self.kfs[f as usize].tree; let d = if t.k(n) == K::DestructuringDeclaration { n } else { t.descendants(n).find(|&c| t.k(c) == K::DestructuringDeclaration).ok_or("a destructuring")? };
                let names = self.entries(f, d); let mut vars = HashMap::new(); let ty = y.t.clone(); let pat = self.pattern(binding, &names, &ty, &mut vars)?; o.push_str(&format!("let {pat} = {};\n", y.s)); self.frames[me].vars.extend(vars); Ok(())
            }
            Expr::LocalFun { .. } => Err("a local function".into()),
            Expr::Assign { target, value } => {
                match target {
                    LValue::Local(v) => { let i = self.frames.len() - 1 - v.depth as usize; let var = self.frames[i].vars.get(&v.slot).cloned().ok_or("a local it does not know")?; let y = self.expr(*value, Some(&var.t)); o.push_str(&format!("{} = {};\n", var.name, y.s)); Ok(()) }
                    LValue::Prop { recv: Recv::This(ThisRef { slot: RecvSlot::Dispatch, .. }), name } => { let n = p.sym(*name); if self.fields.get(n).is_none() { return Err(format!("a write to `{n}`")); } self.used_fields.insert(n.into()); let t = self.fields[n].clone(); let y = self.expr(*value, Some(&t)); o.push_str(&format!("self.{} = {};\n", snake(n), y.s)); Ok(()) }
                    LValue::Field { .. } => Err("a write to a backing field".into()),
                    LValue::Prop { recv: Recv::Expr(r), name } if p.sym(*name) == "modifiedText" => { let r = self.expr0(*r, None)?; let v = self.expr0(*value, None)?; let v = self.sref(v)?; o.push_str(&format!("{}.set_modified_text({v});\n", r.r())); Ok(()) }
                    LValue::Prop { name, .. } => Err(format!("a write to `{}`", p.sym(*name))),
                    LValue::Global(_) => Err("a write to a top-level property".into()),
                    LValue::Index { recv, index } => { let r = self.expr0(*recv, None)?; match r.t.clone() { R::Map(k, v, _) => { let k = self.expr(index[0], Some(&k)); let v = self.expr(*value, Some(&v)); o.push_str(&format!("{}.put({}, {});\n", r.r(), k.s, v.s)); Ok(()) } R::List(t, _) => { let k = self.expr(index[0], Some(&R::Int)); let v = self.expr(*value, Some(&t)); o.push_str(&format!("{}.set_at({}, {});\n", r.r(), k.s, v.s)); Ok(()) } _ => Err("an indexed write".into()) } }
                }
            }
            Expr::AugAssign { target, op, value, mode } => {
                let (n, t) = self.target(target)?; let s = match op { BinOp::Add => "+", BinOp::Sub => "-", BinOp::Mul => "*", BinOp::Div => "/", BinOp::Rem => "%", _ => return Err("an operator assignment".into()) };
                match (&t, mode) {
                    (R::Int | R::Long, _) => { let v = self.expr(*value, Some(&t)); o.push_str(&format!("{n} {s}= {};\n", v.s)); Ok(()) }
                    (R::Str(O::O), _) if s == "+" => { let v = self.expr0(*value, None)?; let mut q = Vec::new(); self.shown(v, &mut q)?; let l = render(&q); let l = self.sref(l)?; o.push_str(&format!("{n}.push_str({l});\n")); Ok(()) }
                    (R::List(a, _) | R::Set(a, _), AugMode::Mutate) => { let v = self.expr0(*value, None)?; let one = !matches!(v.t, R::List(..) | R::Set(..) | R::Seq(_)); let c = match (s, one) { ("+", true) => "add", ("+", false) => "add_all", ("-", true) => "remove", _ => return Err("an operator assignment".into()) }; let v = if one { self.coerce(v, a)? } else { let v = if let R::Seq(_) = v.t { e(format!("{}.to_list()", v.r()), list(v.t.elem())) } else { v }; self.coerce(v, &R::List(a.clone(), O::O))? }; o.push_str(&format!("{n}.{c}({});\n", v.s)); Ok(()) }
                    (R::List(..) | R::Set(..), AugMode::Reassign) if s == "+" => { let y = self.member(x, e(n.clone(), t.clone()).at(), "plus", &[Arg { name: None, value: *value, spread: false }], &[], None)?; let y = self.coerce(y, &t)?; o.push_str(&format!("{n} = {};\n", y.s)); Ok(()) }
                    _ => Err("an operator assignment".into()),
                }
            }
            Expr::IncDec { target, delta, .. } => { let (n, t) = self.target(target)?; if t != R::Int { return Err("++ on something else than an Int".into()); } o.push_str(&format!("{n} {} 1;\n", if *delta > 0 { "+=" } else { "-=" })); Ok(()) }
            Expr::If { cond, then, els } => { let s = self.save(); let t = self.if_text(*cond, *then, *els, &mut |g, b, o| { g.stmt(b, o); Ok(()) })?; self.load(s); o.push_str(&t); o.push('\n'); Ok(()) }
            Expr::When(w) => { let s = self.save(); let mut t = String::new(); let pre = w.subject.is_some(); self.when_text(w, x, &mut t, true, &mut |g, b, o| { g.stmt(b, o); Ok(()) })?; self.load(s); if pre && t.starts_with("let ") { o.push_str(&format!("{{\n{t}}}\n")) } else { o.push_str(&t) } Ok(()) }
            Expr::For { binding, iter, body, id } => {
                let r = self.expr0(*iter, None)?; let (src, t) = self.iterate(r)?; let s = self.save(); let (f, n) = self.lo.nodes[x as usize]; let tr = self.kfs[f as usize].tree;
                let pat = match binding { Binding::Slot(sl) => { let v = tr.children(n).find(|&c| tr.k(c) == K::ValueParameter || tr.k(c) == K::Property); let nm = v.and_then(|v| self.kfs[f as usize].name(v)).map(|s| String::from_utf8_lossy(s).into_owned()).ok_or("a loop variable")?; let nm = self.fresh(&nm); self.frames[me].vars.insert(*sl, Var { name: nm.clone(), t }); nm } b => { let d = tr.descendants(n).find(|&c| tr.k(c) == K::DestructuringDeclaration).ok_or("a loop's destructuring")?; let names = self.entries(f, d); let mut vars = HashMap::new(); let q = self.pattern(b, &names, &t, &mut vars)?; self.frames[me].vars.extend(vars); q } };
                self.loops.push((fun.unwrap_or(0), *id)); let mut b = String::new(); self.stmt(*body, &mut b); self.loops.pop(); self.load(s); o.push_str(&format!("for {pat} in {src} {{\n{b}}}\n")); Ok(())
            }
            Expr::While { cond, body, do_while, id } => {
                let s = self.save(); self.loops.push((fun.unwrap_or(0), *id));
                let r = (|| { if *do_while { let mut b = String::new(); self.stmt(*body, &mut b); let c = self.expr(*cond, Some(&R::Bool)); let c = self.not(c); return Ok(format!("loop {{\n{b}if {} {{\nbreak;\n}}\n}}\n", c.s)); } let c = self.cond(*cond, true); let mut b = String::new(); self.stmt(*body, &mut b); let c = Self::cond_text(&c, &b); Ok::<String, String>(if c == "true" { format!("loop {{\n{b}}}\n") } else { format!("while {c} {{\n{b}}}\n") }) })();
                self.loops.pop(); self.load(s); o.push_str(&r?); Ok(())
            }
            Expr::Elvis { l, r } => { if self.jumps_(*r) { let c = self.narrow(*l); let a = self.expr0(*l, None)?; if !matches!(a.t, R::Opt(_)) { return Ok(()); } let j = self.jump_block(*r); if let Some(at) = c { let n = at.2.name.clone(); let t = a.t.inner().clone(); o.push_str(&format!("let Some({n}) = {} else {j};\n", a.s)); self.rebind(at, t); } else { o.push_str(&format!("if {}.is_none() {j}\n", a.r())); } return Ok(()); } let a = self.expr0(*l, None)?; let mut b = String::new(); self.stmt(*r, &mut b); if let Some((c, n, y)) = &a.chain { o.push_str(&format!("if let Some({n}) = {c} {{\n{y};\n}} else {{\n{b}}}\n")); return Ok(()); } o.push_str(&format!("if {}.is_none() {{\n{b}}}\n", a.r())); Ok(()) }
            Expr::Logic { and, l, r } => { let c = self.expr(*l, Some(&R::Bool)); let c = if *and { c } else { self.not(c) }; let mut b = String::new(); self.stmt(*r, &mut b); o.push_str(&format!("if {} {{\n{b}}}\n", c.s)); Ok(()) }
            Expr::Lit(_) => Ok(()),
            Expr::Call { callee, recv: Recv::Expr(r), safe, args, .. } if self.scoped(callee).is_some() && args.len() == 1 => { let n = self.scoped(callee).unwrap(); self.scope_stmt(x, n, *r, *safe, args[0].value, o) }
            Expr::Call { .. } if self.run_of(x).is_some() => { let f = self.run_of(x).unwrap(); let mut b = String::new(); self.inline_stmt(f, HashMap::new(), &mut b)?; o.push_str(&format!("{{\n{b}}}\n")); Ok(()) }
            _ => { let y = self.expr0(x, None)?; if let Some((c, n, b)) = &y.chain { o.push_str(&format!("if let Some({n}) = {c} {{\n{b};\n}}\n")); return Ok(()); } if y.s == "()" { return Ok(()); } o.push_str(&format!("{};\n", y.s)); Ok(()) }
        }
    }
    fn jumps_(&self, x: ExprId) -> bool { self.leaves_now(x) }
    /// The right side of `?:` that does not come back.
    pub fn leaves_now(&self, x: ExprId) -> bool { match self.p.expr(x) { Expr::Return { .. } | Expr::Throw(_) | Expr::Break(_) | Expr::Continue(_) => true, Expr::Block(v) => v.last().is_some_and(|&x| self.leaves_now(x)), _ => self.run_of(x).is_some_and(|f| matches!(self.p.funs[f as usize].body, Body::Expr(b) if self.leaves_now(b))) } }
    /// A value a `let` keeps: what it borrows must live.
    pub fn hold(&mut self, y: E) -> E {
        if y.tmp && y.t.has_borrow() { let t = y.t.owned(); if let Ok(z) = self.coerce(y.clone(), &t) { return z; } }
        if y.place && !y.t.copy() { let b = match &y.t { R::Str(O::O) => R::Str(O::B), R::List(a, O::O) => R::List(a.clone(), O::B), R::Set(a, O::O) => R::Set(a.clone(), O::B), R::Map(a, b, O::O) => R::Map(a.clone(), b.clone(), O::B), R::Regex(_) => R::Regex(O::B), R::Opt(i) if matches!(**i, R::Str(O::O)) => opt(R::Str(O::B)), t => t.clone() }; if b == y.t { return e(format!("{}.clone()", y.r()), y.t); } if let Ok(z) = self.coerce(y.clone(), &b) { return z; } }
        y
    }
    fn target(&mut self, t: &LValue) -> Res<(String, R)> { match t { LValue::Local(v) => { let i = self.frames.len() - 1 - v.depth as usize; let v = self.frames[i].vars.get(&v.slot).ok_or("a local it does not know")?; Ok((v.name.clone(), v.t.clone())) } LValue::Prop { recv: Recv::This(ThisRef { slot: RecvSlot::Dispatch, .. }), name } => { let n = self.p.sym(*name); let t = self.fields.get(n).cloned().ok_or(format!("a write to `{n}`"))?; self.used_fields.insert(n.into()); Ok((format!("self.{}", snake(n)), t)) } _ => Err("a write to something else than a variable".into()) } }
    /// What a `for` runs over, and its element.
    pub fn iterate(&mut self, r: E) -> Res<(String, R)> {
        let place = r.place || !matches!(r.t, R::List(_, O::O) | R::Set(_, O::O) | R::Map(_, _, O::O) | R::Seq(_));
        Ok(match r.t.clone() {
            R::List(t, _) | R::Set(t, _) => if !place { (r.s, *t) } else if t.copy() { (format!("{}.iter().copied()", r.r()), *t) } else if *t == R::Str(O::O) { (format!("{}.iter().map(String::as_str)", r.r()), R::Str(O::B)) } else { (format!("{}.iter().cloned()", r.r()), *t) },
            R::Map(k, v, _) => (if place { format!("{}.iter().cloned()", r.r()) } else { r.s }, R::Pair(k, v)), R::Seq(t) => (r.s, *t), R::X("IntRange") => (r.s, R::Int), R::Str(_) => (format!("{}.chars_list()", r.r()), R::Char),
            R::Opt(_) => { let y = self.unwrap(r); return self.iterate(y); } t => return Err(format!("a loop over {}", self.rs(&t, ""))),
        })
    }
    fn scoped(&self, c: &Callee) -> Option<&'a str> { let p = self.p; let n = match c { Callee::Method(m) => p.sym(*m), Callee::Builtin(r) => self.row(*r).name, _ => return None }; if ["forEach", "let", "also", "forEachIndexed", "onEach", "forEachDescendantOfType"].contains(&n) { Some(n) } else { None } }
    pub fn inline_stmt(&mut self, f: FunId, vars: HashMap<u16, Var>, o: &mut String) -> Res<()> { let Body::Expr(b) = self.p.funs[f as usize].body else { return Err("a lambda the interpreter refuses".into()) }; self.frames.push(Frame { fun: Some(f), vars, this: false, ext: None, jump: Jump::Inline, ret: None, rets: vec![], ctor: false }); self.stmt(b, o); self.frames.pop(); Ok(()) }
    /// `forEach`, `let`, `also` whose value is not used: a loop, an `if let`, a block.
    fn scope_stmt(&mut self, x: ExprId, name: &str, recv: ExprId, safe: bool, l: ExprId, o: &mut String) -> Res<()> {
        let r = self.expr0(recv, None)?; let lam = if let Expr::Lambda(f) = self.p.expr(l) { Some(*f) } else { None };
        let (r, wrap) = match (&r.t, safe) { (R::Opt(_), true) => { let r = self.hold(r); (e("items", r.t.inner().clone()), Some(r)) } _ => (r, None) };
        match name {
            "forEach" | "onEach" | "forEachIndexed" => {
                let ix = name == "forEachIndexed"; let r = if let R::Opt(_) = r.t { self.unwrap(r) } else { r };
                let (src, t) = if ix { let R::List(t, _) = r.t.clone() else { return Err("forEachIndexed".into()) }; (format!("{}.with_index()", r.r()), *t) } else { self.iterate(r)? };
                let (pat, b) = match lam {
                    Some(f) => { let ps = if ix { vec![R::Int, t] } else { vec![t] }; let (pat, vars) = self.lambda_params(f, &ps)?; let pat = if ix { format!("({pat})") } else { pat }; let Body::Expr(b) = self.p.funs[f as usize].body else { return Err("a lambda the interpreter refuses".into()) }; self.frames.push(Frame { fun: Some(f), vars, this: false, ext: None, jump: Jump::Loop, ret: None, rets: vec![], ctor: false }); self.loops.push((f, u16::MAX)); let mut o = String::new(); self.stmt(b, &mut o); self.loops.pop(); self.frames.pop(); (pat, o) }
                    None => { let Expr::CallableRef(_) = self.p.expr(l) else { return Err("a function value".into()) }; let (f, _) = self.fnarg(l, &[t], Some(&R::Unit))?; let b = f.split_once("| ").map(|x| x.1.to_string()).unwrap_or_default(); ("it".into(), format!("{b};\n")) }
                };
                let t = format!("for {pat} in {src} {{\n{b}}}\n"); match wrap { Some(w) => o.push_str(&format!("if let Some(items) = {} {{\n{t}}}\n", w.s)), None => o.push_str(&t) } Ok(())
            }
            "forEachDescendantOfType" => Err("forEachDescendantOfType()".into()),
            _ => {
                let Some(f) = lam else { let y = self.expr0(x, None)?; o.push_str(&format!("{};\n", y.s)); return Ok(()) };
                let y = wrap.clone().unwrap_or(r.clone()); let t = if wrap.is_some() { y.t.inner().clone() } else { y.t.clone() };
                let (pat, vars) = self.lambda_params(f, &[t])?; let mut b = String::new(); self.inline_stmt(f, vars, &mut b)?;
                let pat = if word(&b, &pat) || pat.starts_with('(') { pat } else { "_".into() };
                if wrap.is_some() { o.push_str(&format!("if let Some({pat}) = {} {{\n{b}}}\n", y.s)) } else { let y = self.hold(y); o.push_str(&format!("{{\nlet {pat} = {};\n{b}}}\n", y.s)) } Ok(())
            }
        }
    }

    // --- comments -------------------------------------------------------------------------------------

    pub fn comments(&mut self, x: ExprId, o: &mut String) { let (f, n) = self.lo.nodes[x as usize]; let n = whole_of(self, f, n); self.comments_at(f, n, o); }
    pub fn comments_at(&mut self, f: u32, n: u32, o: &mut String) {
        let k = &self.kfs[f as usize]; let src = k.utf8.unwrap_or(""); let mut at = k.span(n).0 as usize; let mut v = Vec::new();
        for (i, &(s, t)) in self.cspans[f as usize].iter().enumerate().rev() { if t <= at { if src[t..at].trim().is_empty() { v.push(i); at = s } else { break } } }
        v.reverse(); for i in v { if self.used_comments.insert((f, i)) { let (s, t) = self.cspans[f as usize][i]; o.push_str(&comment(&src[s..t])); } }
    }
    fn trailing(&mut self, x: ExprId, o: &mut String) {
        let (f, n) = self.lo.nodes[x as usize]; let n = whole_of(self, f, n); let k = &self.kfs[f as usize]; let src = k.utf8.unwrap_or(""); let end = k.span(n).1 as usize;
        if let Some((i, &(s, t))) = self.cspans[f as usize].iter().enumerate().find(|(_, c)| c.0 >= end) { let gap = &src[end..s]; if gap.trim().is_empty() && !gap.contains('\n') && self.used_comments.insert((f, i)) { let c = comment(&src[s..t]); if o.ends_with('\n') { o.pop(); } o.push_str(&format!(" {c}")); } }
    }
}
fn whole_of(g: &Gen, f: u32, n: u32) -> u32 { super::types::whole(&g.kfs[f as usize], n) }
pub fn comment(s: &str) -> String {
    if s.starts_with("//") { return format!("{}\n", s.trim_end()); }
    let doc = s.starts_with("/**"); let s = s.trim_start_matches('/').trim_start_matches('*').trim_end_matches('/').trim_end_matches('*');
    let ls: Vec<String> = s.lines().map(|l| l.trim().trim_start_matches('*').trim_end().to_string()).map(|l| l.strip_prefix(' ').map(|x| x.to_string()).unwrap_or(l)).collect();
    let a = ls.iter().position(|l| !l.trim().is_empty()).unwrap_or(0); let b = ls.iter().rposition(|l| !l.trim().is_empty()).map(|i| i + 1).unwrap_or(0);
    ls[a..b.max(a)].iter().map(|l| format!("{}{}{l}\n", if doc { "///" } else { "//" }, if l.is_empty() { "" } else { " " })).collect()
}
fn flush(g: &mut Vec<String>, out: &mut Vec<String>, j: &str) { if g.is_empty() { return; } g.reverse(); out.push(format!("if {} {j}\n", g.join(" || "))); g.clear(); }
/// The negation of a printed condition.
fn neg_text(s: &str) -> String {
    if let Some(x) = s.strip_prefix('!').filter(|x| !top_ops(x)) { return x.strip_prefix('(').and_then(|y| y.strip_suffix(')')).filter(|y| balanced(y)).unwrap_or(x).to_string(); }
    if let Some(x) = s.strip_prefix('!') { if x.ends_with(')') && !x.contains(" && ") && !x.contains(" || ") { let x = x.strip_prefix('(').and_then(|y| y.strip_suffix(')')).filter(|y| balanced(y)).unwrap_or(x); return x.to_string(); } if ident(x) { return x.to_string(); } } for (a, b) in [(".is_some()", ".is_none()"), (".is_none()", ".is_some()"), (".is_empty()", ".is_not_empty()"), (".is_not_empty()", ".is_empty()")] { if let Some(x) = s.strip_suffix(a) { if !x.contains(' ') { return format!("{x}{b}"); } } } for (a, b) in [(" == ", " != "), (" != ", " == ")] { if s.matches(a).count() == 1 && !s.contains(b) && !s.contains("&&") && !s.contains("||") && !s.contains('|') { return s.replacen(a, b, 1); } } if ident(s) || s.ends_with(')') && !s.contains(' ') { format!("!{s}") } else { format!("!({s})") } }
fn neg_of(s: &str) -> String { neg_text(s) }
/// Whether a binary operator or a closure stands outside brackets and strings.
fn top_ops(s: &str) -> bool { let (mut d, mut q, mut esc) = (0, false, false); for c in s.chars() { if q { if esc { esc = false } else if c == '\\' { esc = true } else if c == '"' { q = false } continue; } match c { '"' => q = true, '(' | '[' | '{' => d += 1, ')' | ']' | '}' => d -= 1, ' ' | '|' if d == 0 => return true, _ => {} } } false }
fn balanced(s: &str) -> bool { let mut d = 0; for c in s.chars() { match c { '(' => d += 1, ')' => { d -= 1; if d < 0 { return false; } } _ => {} } } d == 0 }
fn arm(p: &str, t: &str, stmt: bool) -> String { let b = t.trim(); let one = !stmt && !b.contains(";\n") && !b.starts_with("//") && !b.starts_with("let ") && !b.ends_with(';'); if one { format!("{p} => {b},\n") } else { format!("{p} => {{\n{t}}}\n") } }
pub fn ident(s: &str) -> bool { !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_numeric()) }
#[allow(dead_code)] fn unused(p: &Program, x: ExprId) { let mut k = Vec::new(); admit::expr_children(p, x, &mut k); }
