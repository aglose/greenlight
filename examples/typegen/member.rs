//! Members and calls: PSI, detekt's API, the module's own functions, the standard library.
use super::emit::*;
use greenlight::rulesrc::allow::HostClass;
use greenlight::rulesrc::ir::*;
use std::collections::HashMap;
use std::rc::Rc;

fn arg(v: ExprId) -> Arg { Arg { name: None, value: v, spread: false } }

impl<'a> Gen<'a> {
    pub fn chain(&self) -> Vec<ClassId> { let mut v = vec![self.class]; let mut c = self.class; while let Some(SuperRef::Project(s)) = self.p.classes[c as usize].superclass { v.push(s); c = s } v }
    /// The rule's own function of a name: the most derived one.
    pub fn own_fun(&self, name: &str, argc: usize) -> Option<FunId> {
        for c in self.chain() { for &f in self.p.classes[c as usize].methods.iter() { let m = &self.p.funs[f as usize]; if self.p.sym(m.name) == name && m.receiver.is_none() && m.params.len() >= argc && m.params[argc..].iter().all(|q| q.default.is_some()) && m.body != Body::Abstract { return Some(f); } } }
        None
    }
    /// The rule's functions a call by name can mean: one per signature, the most derived.
    fn overloads(&mut self, name: &str, args: &[Arg]) -> Res<Option<FunId>> {
        let mut v: Vec<FunId> = Vec::new(); let mut sigs: Vec<Vec<R>> = Vec::new();
        for c in self.chain() { for &f in self.p.classes[c as usize].methods.iter() { let m = &self.p.funs[f as usize]; if self.p.sym(m.name) == name && m.receiver.is_none() && m.params.len() >= args.len() && m.params[args.len()..].iter().all(|q| q.default.is_some()) && m.body != Body::Abstract { let s = self.sig(f)?.params.clone(); if !sigs.contains(&s) { sigs.push(s); v.push(f) } } } }
        let host = name == "report"; if v.len() + host as usize <= 1 { return Ok(v.first().copied()); }
        let mut ts = Vec::new(); for a in args { let (t, _) = self.probe(|g| if let Expr::Lambda(_) = g.p.expr(a.value) { Ok(R::Open) } else { g.expr0(a.value, None).map(|y| y.t) }); ts.push(t?) }
        if host && matches!(ts[..], [R::Finding]) { return Ok(None); }
        let ok: Vec<FunId> = v.iter().zip(&sigs).filter(|(_, s)| ts.iter().zip(s.iter()).all(|(t, w)| match (t.inner(), w.inner()) { (R::Node(a), R::Node(b)) => self.is_sub(a, b), (R::Open | R::Null | R::Never, _) => true, (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b) })).map(|x| *x.0).collect();
        if ok.len() == 1 { Ok(Some(ok[0])) } else { Err(format!("an overload of `{name}` it cannot choose")) }
    }
    fn overriding(&mut self, f: FunId) -> FunId { let Ok(s) = self.sig(f) else { return f }; let name = self.p.funs[f as usize].name; for c in self.chain() { for &g in self.p.classes[c as usize].methods.iter() { let m = &self.p.funs[g as usize]; if m.name == name && m.receiver.is_none() && m.body != Body::Abstract && self.sig(g).is_ok_and(|t| t.params == s.params) { return g; } } } f }
    fn own_prop(&self, name: &str) -> Option<(ClassId, &'a Prop)> { let p = self.p; self.chain().into_iter().find_map(|c| p.classes[c as usize].props.iter().find(|q| p.sym(q.name) == name && (q.field.is_some() || q.getter.is_some())).map(|q| (c, q))) }
    /// A property of the rule: a field, a getter, or what detekt's `Rule` has.
    pub fn own_get(&mut self, name: &str) -> Res<E> {
        let ctor = self.frames.last().is_some_and(|f| f.ctor);
        if !self.in_rule() { return Err(format!("the rule's `{name}` in a function outside it")); }
        if let Some((_, q)) = self.own_prop(name) {
            if let Some(g) = q.getter { return self.call_fun(g, Some(e("self", R::Rule)), Vec::new(), false); }
            if ctor || self.frames[0].ctor { let t = self.ctor_vals.get(name).cloned().ok_or(format!("`{name}` read before it is set"))?; self.ctor_reads.insert(name.to_string()); return Ok(e(snake(name), t).at()); }
            let t = self.field(name)?; self.used_fields.insert(name.to_string());
            return Ok(e(format!("self.{}", snake(name)), t).at());
        }
        Ok(match name {
            "autoCorrect" => e("cx.auto_correct()", R::Bool),
            "description" => { let t = self.fields.get("description").cloned().ok_or("`description`")?; self.used_fields.insert(name.into()); e("self.description", t).at() }
            "ruleId" => { self.used_fields.insert("issue".into()); let mut x = e("self.issue.id", R::Str(O::O)); x.place = true; x }
            "config" if self.frames[0].ctor => e("config", R::Config),
            "javaClass" => e("self", R::Class(self.p.sym(self.p.classes[self.class as usize].name).into())),
            _ => return Err(format!("the rule's `{name}`")),
        })
    }
    fn in_rule(&self) -> bool { self.frames[0].ctor || self.frames[0].fun.is_some_and(|f| self.p.funs[f as usize].owner.is_some_and(|c| self.chain().contains(&c))) }
    fn field(&mut self, name: &str) -> Res<R> { self.fields.get(name).cloned().ok_or(format!("field `{name}` is not converted")) }
    pub fn global(&mut self, k: GlobalKey) -> Res<E> {
        let t = match self.gtypes.get(&k) { Some(t) => t.clone(), None => { let t = self.global_type(k)?; self.gtypes.insert(k, t.clone()); t } };
        let n = self.global_name(k);
        if self.frames[0].fun.is_none() { if let Some(q) = self.gparts.get(&n) { let mut y = e(n, t); y.parts = Some(q.clone()); return Ok(y); } }
        if t == R::Str(O::O) { return Ok(e(format!("{n}.as_str()"), R::Str(O::B))); }
        Ok(e(n, t).at())
    }
    pub fn global_init(&self, k: GlobalKey) -> Res<(ExprId, u32, Option<ExprId>)> {
        match k {
            GlobalKey::G(g) => { let g = &self.p.globals[g as usize]; if g.mutable { return Err("a mutable top-level property".into()); } if g.delegate { return Err("a delegated top-level property".into()); } match g.init { Body::Expr(b) => Ok((b, g.pos.file as u32, None)), _ => Err("a top-level property without a value".into()) } }
            GlobalKey::Obj(c, f) => { let c = &self.p.classes[c as usize]; if c.fields[f as usize].mutable { return Err("a mutable property of an object".into()); } for s in c.init.iter() { if let InitStep::Field { field, init } = s { if *field == f { return Ok((*init, c.pos.file as u32, None)); } } } Err("an object property without a value".into()) }
        }
    }
    fn global_type(&mut self, k: GlobalKey) -> Res<R> {
        let (b, ..) = self.global_init(k)?; let fr = std::mem::take(&mut self.frames); let gc = self.gclass; self.gclass = if let GlobalKey::Obj(c, _) = k { Some(c) } else { None };
        self.frames.push(Frame { fun: None, vars: HashMap::new(), this: false, ext: None, jump: Jump::Fun, ret: None, rets: vec![], ctor: false });
        let ((r, _), bad) = self.probe(|g| (g.expr0(b, None), 0)); self.frames = fr; self.gclass = gc; let r = r?; if bad { return Err("a top-level property that is not converted".into()); }
        if let Some(q) = &r.parts { if q.iter().all(|q| matches!(q, Part::Lit(_))) { let n = self.global_name(k); self.gparts.insert(n, q.clone()); return Ok(R::Str(O::S)); } }
        if self.const_strs(b).is_some() { let set = matches!(self.p.expr(b), Expr::Call { callee: Callee::Builtin(r), .. } if self.row(*r).name == "setOf"); return Ok(R::List(Box::new(R::Str(O::S)), if set { O::S } else { O::B })); }
        Ok(self.stored(r.t, Some(b)))
    }
    /// `listOf("a", "b")` or `setOf` of different literals: a constant slice says the same.
    pub fn const_strs(&self, b: ExprId) -> Option<Vec<String>> {
        let Expr::Call { callee: Callee::Builtin(r), args, recv, .. } = self.p.expr(b) else { return None }; if !matches!(recv, Recv::None) { return None; } let n = self.row(*r).name; if !matches!(n, "listOf" | "setOf") || args.is_empty() { return None; }
        let mut v: Vec<String> = Vec::new(); for a in args.iter() { let Expr::Lit(Lit::Str(s)) = self.p.expr(a.value) else { return None }; let s = lit(self.p.sym(*s)); if n == "setOf" && v.contains(&s) { return None; } v.push(s) } Some(v)
    }
    /// A type to hold for longer: no borrowed strings, an empty collection's element from the resolver.
    pub fn stored(&self, t: R, init: Option<ExprId>) -> R { let t = if format!("{t:?}").contains("Open") || t == R::Null { init.and_then(|b| self.known(b, O::O)).unwrap_or(t) } else { t }; t.owned() }
    fn global_name(&mut self, k: GlobalKey) -> String {
        if let Some(n) = self.gnames.get(&k) { return n.clone(); }
        let base = match k { GlobalKey::G(g) => upper(self.p.sym(self.p.globals[g as usize].name)), GlobalKey::Obj(c, f) => upper(self.p.sym(self.p.classes[c as usize].fields[f as usize].name)) };
        let n = if self.gnames.values().any(|v| *v == base) { match k { GlobalKey::Obj(c, _) => { let o = &self.p.classes[c as usize]; let o = if o.kind == ClassKind::Companion { o.outer.unwrap_or(c) } else { c }; format!("{}_{base}", upper(self.p.sym(self.p.classes[o as usize].name))) } _ => format!("{base}_2") } } else { base };
        self.gnames.insert(k, n.clone()); self.globals.push((n.clone(), k)); n
    }

    pub fn get(&mut self, x: ExprId, recv: &Recv, name: &str, safe: bool) -> Res<E> {
        match recv {
            Recv::This(ThisRef { depth, slot: RecvSlot::Dispatch }) => {
                let i = self.frames.len() - 1 - *depth as usize;
                if let (None, false, Some(c)) = (self.frames[i].fun, self.frames[i].ctor, self.gclass) { return self.object_get(c, name); }
                if let Some(c) = self.frames[i].fun.and_then(|f| self.p.funs[f as usize].owner).filter(|c| !self.chain().contains(c)) { return self.object_get(c, name); }
                self.own_get(name)
            }
            Recv::Object(c) => self.object_get(*c, name),
            Recv::This(t) => { let i = self.frames.len() - 1 - t.depth as usize; let v = self.frames[i].ext.clone().ok_or("`this` of a scope function")?; let v = e(v.name, v.t).at(); if safe { self.safe(v, |g, it| g.member(x, it, name, &[], &[], None)) } else { self.member(x, v, name, &[], &[], None) } }
            Recv::Expr(r) => { let r = self.expr0(*r, None)?; if safe { self.safe(r, |g, it| g.member(x, it, name, &[], &[], None)) } else { self.member(x, r, name, &[], &[], None) } }
            Recv::Super { .. } => Err(format!("super.{name}")),
            _ => Err(format!("`{name}` without a receiver")),
        }
    }
    fn object_get(&mut self, c: ClassId, name: &str) -> Res<E> {
        let q = self.p.classes[c as usize].props.iter().find(|q| self.p.sym(q.name) == name).ok_or(format!("`{name}` of an object"))?;
        if q.delegated { return Err("a delegated property of an object".into()); }
        if let Some(g) = q.getter { return self.call_fun(g, None, Vec::new(), false); }
        self.global(GlobalKey::Obj(c, q.field.ok_or("an object property without a value")?))
    }
    /// `recv?.inner`: `map` or `and_then`, by whether the member itself can be missing.
    pub fn safe(&mut self, recv: E, inner: impl FnOnce(&mut Self, E) -> Res<E>) -> Res<E> {
        let R::Opt(t) = recv.t.clone() else { return inner(self, recv) };
        let (recv, t, tmp) = match &*t { R::Str(O::O) | R::List(_, O::O) => { let w = opt(match &*t { R::Str(_) => R::Str(O::B), R::List(a, _) => R::List(a.clone(), O::B), _ => unreachable!() }); let tmp = !recv.place; let y = self.coerce(recv, &w)?; (y, w.inner().clone(), tmp) } _ if recv.place && !t.copy() => (e(format!("{}.clone()", recv.r()), recv.t.clone()), (*t).clone(), false), _ => { let tm = recv.tmp; (recv, (*t).clone(), tm) } };
        let mut it = e("\u{2}", t.clone()); it.place = true; it.tmp = tmp;
        let mut y = inner(self, it)?;
        // A borrow of a value the closure owns does not outlive it.
        if tmp && matches!(y.t.inner(), R::Str(O::B)) { y = if let R::Opt(_) = y.t { e(format!("{}.map(str::to_string)", y.r()), opt(R::Str(O::O))) } else { e(format!("{}.to_string()", y.r()), R::Str(O::O)) }; }
        let n = ["it", "x", "y", "z", "w"].into_iter().find(|n| !word(&y.s, n)).unwrap_or("it_"); let body = y.s.replace('\u{2}', n);
        if let R::Opt(_) = y.t { return Ok(if body == n { recv } else { e(format!("{}.and_then(|{n}| {body})", recv.r()), y.t) }); }
        let mut z = e(format!("{}.map(|{n}| {body})", recv.r()), if y.t == R::Never { y.t.clone() } else { opt(y.t.clone()) }); z.chain = Some((recv.r(), n.to_string(), body)); Ok(z)
    }

    // --- calls ----------------------------------------------------------------------------------------

    pub fn call(&mut self, x: ExprId, callee: &Callee, recv: &Recv, safe: bool, args: &[Arg], targs: &[Ty], want: Option<&R>) -> Res<E> {
        let p = self.p;
        if args.iter().any(|a| a.spread) { return Err("a spread argument".into()); }
        match callee {
            Callee::Fun(f) => match recv {
                Recv::Expr(r) => { let r = self.expr0(*r, None)?; if safe { let r2 = r; self.safe(r2, |g, it| g.call_fun_args(*f, Some(it), args)) } else { self.call_fun_args(*f, Some(r), args) } }
                Recv::This(ThisRef { depth, slot: RecvSlot::Extension }) if p.funs[*f as usize].receiver.is_some() || p.funs[*f as usize].owner.is_none() => { let i = self.frames.len() - 1 - *depth as usize; let v = self.frames[i].ext.clone().ok_or("`this` of a scope function")?; let v = e(v.name, v.t).at(); if safe { self.safe(v, |g, it| g.call_fun_args(*f, Some(it), args)) } else { self.call_fun_args(*f, Some(v), args) } }
                Recv::Super { .. } => { let f = *f; self.call_fun_args(f, None, args) }
                _ => { let mut f = *f; let fm = &p.funs[f as usize]; if fm.owner.is_some_and(|c| self.chain().contains(&c)) && fm.receiver.is_none() { f = self.overriding(f) } self.call_fun_args(f, None, args) }
            },
            Callee::Ext(fs) => {
                let r = match recv { Recv::Expr(r) => self.expr0(*r, None)?, Recv::This(t) => { let i = self.frames.len() - 1 - t.depth as usize; if t.slot == RecvSlot::Dispatch { e("self", R::Rule) } else { let v = self.frames[i].ext.clone().ok_or("`this` of a scope function")?; e(v.name, v.t).at() } } _ => return Err("an extension without a receiver".into()) };
                let pick = |g: &mut Self, t: &R| -> Option<FunId> { for &f in fs.iter() { let Ok(s) = g.sig(f) else { if fs.len() == 1 { return Some(f) } continue }; let Some(w) = &s.ext else { continue }; if fs.len() == 1 { return Some(f); } match (t.inner(), w.inner()) { (R::Node(a), R::Node(b)) if g.is_sub(a, b) => return Some(f), (R::Node(_), _) | (_, R::Node(_)) => {} (a, b) if std::mem::discriminant(a) == std::mem::discriminant(b) => return Some(f), _ => {} } } None };
                let f = pick(self, &r.t).ok_or("an extension it cannot choose")?;
                if safe { self.safe(r, |g, it| g.call_fun_args(f, Some(it), args)) } else { self.call_fun_args(f, Some(r), args) }
            }
            Callee::Method(m) => {
                let name = p.sym(*m);
                match recv {
                    Recv::Super { .. } => self.super_call(x, name, args),
                    Recv::This(ThisRef { depth, slot: RecvSlot::Dispatch }) => {
                        let i = self.frames.len() - 1 - *depth as usize;
                        if let Some(c) = self.frames[i].fun.and_then(|f| p.funs[f as usize].owner).filter(|c| !self.chain().contains(c)) { return self.object_call(c, name, args); }
                        if self.in_rule() { if let Some(f) = self.overloads(name, args)? { return self.call_fun_args(f, None, args); } }
                        self.host_call(name, args)
                    }
                    Recv::Object(c) => self.object_call(*c, name, args),
                    Recv::This(t) => { let i = self.frames.len() - 1 - t.depth as usize; let v = self.frames[i].ext.clone().ok_or("`this` of a scope function")?; let v = e(v.name, v.t).at(); if safe { self.safe(v, |g, it| g.member(x, it, name, args, targs, None)) } else { self.member(x, v, name, args, targs, want) } }
                    Recv::Expr(r) => { let r = self.expr0(*r, None)?; if r.t == R::Rule { return self.host_call(name, args); } if safe { self.safe(r, |g, it| g.member(x, it, name, args, targs, None)) } else { self.member(x, r, name, args, targs, want) } }
                    _ => Err(format!("`{name}` without a receiver")),
                }
            }
            Callee::Builtin(r) => self.builtin(x, *r, recv, safe, args, targs, want),
            Callee::Ctor(c) if self.is_struct(*c) => {
                let fs = self.struct_fields(*c)?; let k = &p.classes[*c as usize]; let mut v = Vec::new(); if args.len() != fs.len() { return Err("a class built with a default argument".into()); }
                for (i, a) in args.iter().enumerate() { let j = match a.name { Some(n) => k.ctor_params.iter().position(|q| q.name == n).ok_or("a named argument")?, None => i }; let y = self.expr(a.value, Some(&fs[j].1)); v.push(format!("{}: {}", snake(&fs[j].0), y.s)); }
                if !self.enums.contains(c) { self.enums.push(*c) } Ok(e(format!("{} {{ {} }}", p.sym(k.name), v.join(", ")), R::Proj(*c)).prec(0))
            }
            Callee::Ctor(c) => { self.proj_class(*c)?; Err("a rule built by a rule".into()) }
            Callee::Invoke => { let Recv::Expr(r) = recv else { return Err("a call of a function value".into()) }; let f = self.expr0(*r, None)?; let R::Fn(ps, ret) = f.t.clone() else { return Err("a call of a function value".into()) }; if safe { return Err("a safe call of a function value".into()); } let a: Vec<String> = args.iter().zip(&ps).map(|(a, t)| self.expr(a.value, Some(t)).s).collect(); Ok(e(format!("{}({})", f.r(), a.join(", ")), (*ret).clone())) }
        }
    }
    fn object_call(&mut self, c: ClassId, name: &str, args: &[Arg]) -> Res<E> {
        let k = &self.p.classes[c as usize];
        let f = k.methods.iter().copied().find(|&f| { let m = &self.p.funs[f as usize]; self.p.sym(m.name) == name && m.receiver.is_none() && m.params.len() >= args.len() }).ok_or(format!("`{name}` of an object"))?;
        self.call_fun_args(f, None, args)
    }
    fn super_call(&mut self, _x: ExprId, name: &str, args: &[Arg]) -> Res<E> {
        let cur = self.frames.iter().find_map(|f| f.fun).and_then(|f| self.p.funs[f as usize].owner).ok_or("super outside a member")?;
        let chain = self.chain(); let at = chain.iter().position(|&c| c == cur).unwrap_or(0);
        for &c in &chain[at + 1..] { for &f in self.p.classes[c as usize].methods.iter() { if self.p.sym(self.p.funs[f as usize].name) == name { return self.call_fun_args(f, None, args); } } }
        if name == "preVisit" || name == "postVisit" { return Ok(e("()", R::Unit)); }
        let Some((sn, class)) = self.tb.hooks.get(name).cloned().or((name == "visit").then(|| ("visit".into(), "KtFile".into()))) else { return Err(format!("super.{name}")) };
        if self.frames.iter().any(|f| f.jump == Jump::Closure) { return Err("super.visit in a lambda".into()); }
        let a = self.expr(args[0].value, Some(&node(&class))); Ok(e(format!("self.super_{sn}(cx, {})", a.s), R::Unit))
    }
    /// What detekt's `Rule` and the visitor give a rule.
    pub fn host_call(&mut self, name: &str, args: &[Arg]) -> Res<E> {
        match name {
            "run" if args.len() == 1 => { let Expr::Lambda(f) = self.p.expr(args[0].value) else { return Err("run".into()) }; self.inline(*f, HashMap::new(), None) }
            "report" => { let a = self.expr0(args[0].value, None)?; if a.t != R::Finding && a.t != R::Never { return Err("report of several findings".into()); } Ok(e(format!("cx.report({})", a.s), R::Unit)) }
            "valueOrDefault" if self.frames[0].ctor => self.option(args),
            // An option read while visiting: a field, read once.
            "valueOrDefault" if self.in_rule() && args.len() == 2 => { let y = self.option(args)?; let k = self.const_text(args[0].value).ok_or("an option whose name is not a literal")?; if self.const_text(args[1].value).is_none() && !matches!(self.p.expr(args[1].value), Expr::Lit(_)) { return Err("an option whose default is not a literal".into()); } let n = snake(&k); if !self.extra.iter().any(|x| x.0 == n) { self.extra.push((n.clone(), y.t.clone(), y.s)); } let mut z = e(format!("self.{n}"), y.t); z.place = true; Ok(z) }
            n if self.tb.hooks.contains_key(n) => { let (sn, class) = self.tb.hooks[n].clone(); let a = self.expr(args[0].value, Some(&node(&class))); Ok(e(format!("self.{sn}(cx, {})", a.s), R::Unit)) }
            _ => Err(format!("the rule's `{name}()`")),
        }
    }
    fn option(&mut self, args: &[Arg]) -> Res<E> {
        let n = self.expr0(args[0].value, None)?; let d = self.expr0(args[1].value, None)?; let n = self.sref(n)?; self.option_of(&n, d)
    }
    /// The text of a constant string.
    pub fn const_text(&self, x: ExprId) -> Option<String> { match self.p.expr(x) { Expr::Lit(Lit::Str(s)) => Some(self.p.sym(*s).to_string()), Expr::Global(g) => match self.p.globals[*g as usize].init { Body::Expr(b) => self.const_text(b), _ => None }, Expr::Get { recv: Recv::Object(c), name, .. } => { let c = &self.p.classes[*c as usize]; let q = c.props.iter().find(|q| q.name == *name)?.field?; c.init.iter().find_map(|s| match s { InitStep::Field { field, init } if *field == q => self.const_text(*init), _ => None }) } _ => None } }
    pub fn option_of(&mut self, n: &str, d: E) -> Res<E> {
        let t = match &d.t { R::Str(_) => R::Str(O::O), R::List(..) => list(R::Str(O::O)), R::Bool | R::Int => d.t.clone(), t => return Err(format!("an option of type {}", self.rs(t, ""))) };
        let d = self.coerce(d, &t)?; Ok(e(format!("config.value({n}, {})", d.s), t))
    }
    pub fn fname(&mut self, f: FunId) -> String {
        if let Some(n) = self.names.get(&f) { return n.clone(); }
        let m = &self.p.funs[f as usize]; let base = snake(self.p.sym(m.name)).trim_start_matches('<').to_string();
        let own = m.owner.is_some_and(|c| self.chain().contains(&c));
        // A base class's function the rule overrides and calls through `super`.
        let base = if own && self.own_fun(self.p.sym(m.name), m.params.len()).is_some_and(|g| g != f) && m.receiver.is_none() { format!("{}_{base}", snake(self.p.sym(self.p.classes[m.owner.unwrap() as usize].name))) } else { base };
        let mut n = base.clone(); let mut i = 2; while self.taken.contains_key(&n) { n = format!("{base}_{i}"); i += 1; }
        self.taken.insert(n.clone(), f); self.names.insert(f, n.clone()); n
    }
    fn call_fun_args(&mut self, f: FunId, ext: Option<E>, args: &[Arg]) -> Res<E> {
        let fm = &self.p.funs[f as usize];
        let mut v: Vec<Option<A>> = fm.params.iter().map(|_| None).collect();
        for (i, a) in args.iter().enumerate() { let k = match a.name { Some(n) => fm.params.iter().position(|q| q.name == n).ok_or("a named argument it cannot place")?, None => i }; *v.get_mut(k).ok_or("too many arguments")? = Some(A::Ex(a.value)); }
        // A lambda after the parentheses is the last parameter's.
        if let Some(l) = args.last() { if l.name.is_none() && matches!(self.p.expr(l.value), Expr::Lambda(_)) && args.len() < v.len() { let k = args.len() - 1; if matches!(self.sig(f)?.params.get(k), Some(t) if !matches!(t, R::Fn(..))) { let n = v.len(); v[n - 1] = v[k].take(); } } }
        self.call_fun(f, ext, v.into_iter().collect::<Vec<_>>(), true)
    }
    pub fn call_fun(&mut self, f: FunId, ext: Option<E>, args: Vec<Option<A>>, _call: bool) -> Res<E> {
        let p = self.p; let fm = &p.funs[f as usize];
        if let FunKind::Local = fm.kind { return Err("a local function".into()); }
        match fm.body { Body::Abstract => return Err("an abstract function".into()), Body::Refused(_) => return Err("a function the interpreter refuses".into()), _ => {} }
        let s = self.sig(f)?; let own = fm.owner.is_some_and(|c| self.chain().contains(&c));
        if own && self.frames[0].ctor { return Err("the constructor calls a function of the rule".into()); }
        let ret = self.ret_of(f)?;
        let (cx, _) = self.effects(f);
        let mut a: Vec<String> = Vec::new();
        if cx { a.push("cx".into()); }
        if let Some(w) = &s.ext { let Some(r) = ext else { return Err("an extension without a receiver".into()) }; if *w != R::Rule { let y = self.coerce(r, w)?.s; a.push(up(y, w)); } }
        for (i, q) in fm.params.iter().enumerate() {
            let w = s.params.get(i).ok_or("a parameter it cannot type")?.clone();
            if w == R::Rule { continue; }
            match args.get(i).and_then(|a| a.as_ref()) {
                Some(A::Ex(x)) => { let y = if let R::Fn(ps, r) = &w { let (s, _) = self.fnarg(*x, ps, Some(r))?; e(s, w.clone()) } else { self.expr(*x, Some(&w)) }; a.push(up(y.s, &w)) }
                Some(A::E(y)) => { let y = self.coerce(y.clone(), &w)?; a.push(up(y.s, &w)) }
                None => { let d = q.default.ok_or("a missing argument")?; let fr = std::mem::take(&mut self.frames); self.frames.push(Frame { fun: Some(f), vars: HashMap::new(), this: own, ext: None, jump: Jump::Fun, ret: None, rets: vec![], ctor: false }); let y = if let R::Fn(ps, r) = &w { self.fnarg(d, ps, Some(r)).map(|y| e(y.0, w.clone())) } else { self.expr0(d, Some(&w)).and_then(|y| self.coerce(y, &w)) }; self.frames = fr; a.push(y.map_err(|_| "a default argument that depends on others")?.s) }
            }
        }
        if !self.seen.contains(&f) { self.seen.insert(f); self.queue.push(f); }
        let n = self.fname(f); let obj = fm.owner.filter(|_| !own).map(|c| { let k = &p.classes[c as usize]; let c = if k.kind == ClassKind::Companion { k.outer.unwrap_or(c) } else { c }; p.sym(p.classes[c as usize].name).to_string() }); let _ = obj;
        let mut y = e(format!("{}{n}({})", if own { "self." } else { "" }, a.join(", ")), ret); y.tmp = false; Ok(y)
    }
    /// Whether a function reports (`cx`) and changes the rule (`&mut self`).
    pub fn effects(&self, f: FunId) -> (bool, bool) {
        let mut seen = std::collections::HashSet::new(); let mut todo = vec![f]; let mut r = (false, false);
        while let Some(f) = todo.pop() {
            if !seen.insert(f) { continue; }
            let mut ex = vec![]; if let Body::Expr(b) = self.p.funs[f as usize].body { ex.push(b) }
            while let Some(x) = ex.pop() {
                greenlight::rulesrc::admit::expr_children(self.p, x, &mut ex);
                let own = |rc: &Recv| match rc { Recv::This(ThisRef { slot: RecvSlot::Dispatch, .. }) => true, Recv::Expr(y) => matches!(self.p.expr(*y), Expr::Get { recv: Recv::This(ThisRef { slot: RecvSlot::Dispatch, .. }), .. } | Expr::Field { .. }), _ => false };
                match self.p.expr(x) {
                    Expr::Lambda(g) => if let Body::Expr(b) = self.p.funs[*g as usize].body { ex.push(b) },
                    Expr::CallableRef(RefTarget::Fun(g)) => todo.push(*g),
                    Expr::CallableRef(RefTarget::Bound { name, .. }) => for c in self.chain() { for &g in self.p.classes[c as usize].methods.iter() { if self.p.funs[g as usize].name == *name { todo.push(g) } } },
                    Expr::Call { callee: Callee::Fun(g), .. } => todo.push(*g), Expr::Call { callee: Callee::Ext(gs), .. } => todo.extend(gs.iter()),
                    Expr::Get { recv: Recv::This(ThisRef { slot: RecvSlot::Dispatch, .. }), name, .. } => { let n = self.p.sym(*name); if n == "autoCorrect" { r.0 = true } if let Some((_, q)) = self.own_prop(n) { if let Some(g) = q.getter { todo.push(g) } } }
                    Expr::Global(g) => if let Some(g) = self.p.globals[*g as usize].getter { todo.push(g) },
                    Expr::Call { callee: Callee::Method(m), recv, args, .. } => {
                        let n = self.p.sym(*m);
                        if n == "report" { r.0 = true }
                        if self.tb.hooks.contains_key(n) || (n == "visit" && matches!(recv, Recv::Super { .. })) || n == "accept" || n == "acceptChildren" { r = (true, true) }
                        if matches!(recv, Recv::This(ThisRef { slot: RecvSlot::Dispatch, .. }) | Recv::Super { .. }) { for c in self.chain() { for &g in self.p.classes[c as usize].methods.iter() { if self.p.sym(self.p.funs[g as usize].name) == n && self.p.funs[g as usize].params.len() >= args.len() { todo.push(g) } } } }
                        if own(recv) && MUTATES.contains(&n) { r.1 = true }
                    }
                    Expr::Assign { target, .. } | Expr::AugAssign { target, .. } | Expr::IncDec { target, .. } => if matches!(target, LValue::Field { .. } | LValue::Prop { recv: Recv::This(ThisRef { slot: RecvSlot::Dispatch, .. }), .. }) { r.1 = true },
                    _ => {}
                }
            }
        }
        r
    }
    /// A function's result type: the declared one, strings `&'f str` when every result is the file's own text.
    pub fn ret_of(&mut self, f: FunId) -> Res<R> {
        if let Some(r) = self.rets.get(&f) { return Ok(r.clone()); }
        let s = self.sig(f)?; let fm = &self.p.funs[f as usize];
        let Body::Expr(b) = fm.body else { return Err("a function without a body".into()) };
        let block = self.is_block(f);
        if block && s.ret.is_none() { self.rets.insert(f, R::Unit); return Ok(R::Unit); }
        let strs = s.ret.as_ref().is_none_or(|r| matches!(r.inner(), R::Str(_)) || matches!(r.inner(), R::List(x, _) | R::Set(x, _) if matches!(**x, R::Str(_))));
        if !strs { let r = s.ret.clone().unwrap(); self.rets.insert(f, r.clone()); return Ok(r); }
        let declared = s.ret.clone().or_else(|| self.known(b, O::O));
        if self.busy.contains(&f) { return declared.ok_or("a recursive function without a declared type".into()); }
        self.busy.push(f);
        let fr = std::mem::take(&mut self.frames);
        let ff = self.fun_frame(f, &s, None); self.frames.push(ff);
        let (t, _) = self.probe(|g| { let mut o = String::new(); let t = g.tail(b, &super::stmt::Tail::Ret, &mut o); let mut rs = std::mem::take(&mut g.frames[0].rets); if let Ok(t) = t { rs.push(t) } let mut j = R::Never; for r in rs { j = match g.join(&j, &r, None) { Ok(j) => j, Err(_) => return None } } Some(j) });
        self.frames = fr; self.busy.pop();
        let file_text = |t: &R| matches!(t, R::Str(O::S | O::F));
        let r = match (declared, t) {
            (Some(d), Some(t)) => { let ok = match t.inner() { R::List(x, _) | R::Set(x, _) => file_text(x), x => file_text(x) }; if ok { match (&d, t.inner()) { (R::Opt(_), i) => opt(i.owned_text()), (_, i) => i.owned_text() } } else { d.owned() } }
            (Some(d), None) => d, (None, Some(t)) if t != R::Never && t != R::Null => t.owned(), _ => return Err("a result type it cannot infer".into()),
        };
        self.rets.insert(f, r.clone()); Ok(r)
    }
    pub fn is_block(&self, f: FunId) -> bool { let &(file, n) = &self.lo.fun_nodes[&f]; let t = self.kfs[file as usize].tree; t.children(n).any(|c| t.k(c) == greenlight::kotlin::K::Block) }
    pub fn fun_frame(&mut self, f: FunId, s: &Sig, ret: Option<R>) -> Frame {
        let fm = &self.p.funs[f as usize]; let mut vars = HashMap::new();
        for (i, q) in fm.params.iter().enumerate() { let mut n = snake(self.p.sym(q.name)); if self.taken.contains_key(&n) { n.push('_') } vars.insert(q.slot, Var { name: n, t: s.params.get(i).cloned().unwrap_or(R::Open) }); }
        Frame { fun: Some(f), vars, this: true, ext: s.ext.clone().map(|t| Var { name: "this".into(), t }), jump: Jump::Fun, ret, rets: vec![], ctor: false }
    }

    // --- lambdas --------------------------------------------------------------------------------------

    /// A lambda or callable reference as a Rust closure, and its result type.
    pub fn fnarg(&mut self, x: ExprId, ps: &[R], want: Option<&R>) -> Res<(String, R)> {
        match self.p.expr(x) {
            Expr::Lambda(f) => {
                let f = *f; let fm = &self.p.funs[f as usize]; let Body::Expr(b) = fm.body else { return Err("a lambda the interpreter refuses".into()) };
                if self.leaves_closure(b) { return Err("a jump out of a lambda".into()); }
                let (pat, vars) = self.lambda_params(f, ps)?;
                let fr = |ret: Option<R>| Frame { fun: Some(f), vars: vars.clone(), this: false, ext: None, jump: Jump::Closure, ret, rets: vec![], ctor: false };
                let w = match want { Some(w) => w.clone(), None => {
                    self.frames.push(fr(None)); let (r, _) = self.probe(|g| { let mut o = String::new(); let t = g.tail(b, &super::stmt::Tail::Ret, &mut o)?; let mut j = t; for r in std::mem::take(&mut g.frames.last_mut().unwrap().rets) { j = g.join(&j, &r, None)? } Ok::<R, String>(j) }); self.frames.pop();
                    let r = r?; if r.has_borrow() { r.owned() } else { r } } };
                self.frames.push(fr(Some(w.clone())));
                let body = self.closure_body(b, &w); self.frames.pop();
                let mv = ""; let body = body?;
                // A parameter the body never names.
                let pat = if ident_(&pat) && !word(&body, &pat) { "_".to_string() } else { pat };
                Ok((format!("{mv}|{pat}| {body}"), w))
            }
            Expr::CallableRef(t) => {
                let names = ["it", "b"]; let mut args: Vec<E> = ps.iter().enumerate().map(|(i, t)| e(names[i.min(1)], t.clone()).at()).collect();
                let y = match t {
                    RefTarget::Fun(f) => { let f = *f; let ext = if self.p.funs[f as usize].receiver.is_some() { Some(args.remove(0)) } else { None }; self.call_fun(f, ext, args.into_iter().map(|a| Some(A::E(a))).collect(), true)? }
                    RefTarget::Bound { recv, name } => { let n = self.p.sym(*name); if !matches!(self.p.expr(*recv), Expr::This(_)) { let r = self.expr0(*recv, None)?; let it = args.remove(0); let y = match (n, &r.t) { ("contains", _) => self.contains(r, it)?, ("containsMatchIn" | "matches", R::Regex(_)) => { let v = self.sref(it)?; e(format!("{}.{}({v})", r.r(), snake_m(n)), R::Bool) } _ => return Err("a bound callable reference".into()) }; return Ok((format!("|it| {}", y.s), R::Bool)); } let f = self.own_fun(n, args.len()).ok_or("a bound callable reference")?; self.call_fun(f, None, args.into_iter().map(|a| Some(A::E(a))).collect(), true)? }
                    RefTarget::Unbound { name, .. } => { let n = self.p.sym(*name).to_string(); let r = args.remove(0); self.member(x, r, &n, &[], &[], None)? }
                    _ => return Err("a callable reference".into()),
                };
                let y = match want { Some(w) => self.coerce(y, w)?, None => y };
                let y = if y.t.has_borrow() { let o = y.t.owned(); self.coerce(y, &o)? } else { y };
                Ok((format!("|{}| {}", names[..ps.len()].join(", "), y.s), y.t))
            }
            Expr::Local(_) => { let y = self.expr0(x, None)?; let R::Fn(_, r) = &y.t else { return Err("a function value".into()) }; let r = (**r).clone(); Ok((format!("&{}", y.s), r)) }
            _ => Err("a function value".into()),
        }
    }
    pub fn leaves_closure(&self, x: ExprId) -> bool {
        match self.p.expr(x) { Expr::Return { target: ReturnTarget::Fun(_), .. } | Expr::Break(_) | Expr::Continue(_) => { if let Expr::Break(l) | Expr::Continue(l) = self.p.expr(x) { return !self.within(l.owner) } return true; } _ => {} }
        let mut k = Vec::new(); greenlight::rulesrc::admit::expr_children(self.p, x, &mut k); if let Expr::Lambda(f) = self.p.expr(x) { if let Body::Expr(b) = self.p.funs[*f as usize].body { k.push(b) } } k.into_iter().any(|c| self.leaves_closure(c))
    }
    fn within(&self, f: FunId) -> bool { matches!(self.p.funs[f as usize].kind, FunKind::Lambda) }
    pub fn lambda_params(&mut self, f: FunId, ps: &[R]) -> Res<(String, HashMap<u16, Var>)> {
        let fm = &self.p.funs[f as usize]; let mut vars = HashMap::new(); let mut pats = Vec::new();
        for (i, t) in ps.iter().enumerate() {
            let Some(q) = fm.params.get(i) else { pats.push("_".to_string()); continue };
            match &q.destructure {
                None => { let n = self.fresh(self.p.sym(q.name)); let n = if n == "__" { "_".into() } else { n }; pats.push(n.clone()); vars.insert(q.slot, Var { name: n, t: t.clone() }); }
                Some(b) => { let names = self.destructured(f, i); pats.push(self.pattern(b, &names, t, &mut vars)?) }
            }
        }
        Ok((pats.join(", "), vars))
    }
    /// The names of `(a, b)` in a lambda's parameter `i`.
    fn destructured(&self, f: FunId, i: usize) -> Vec<String> {
        use greenlight::kotlin::K; let &(file, n) = &self.lo.fun_nodes[&f]; let k = &self.kfs[file as usize]; let t = k.tree;
        let Some(l) = t.descendants(n).find(|&c| t.k(c) == K::ValueParameterList) else { return vec![] }; let Some(v) = t.children(l).filter(|&c| t.k(c) == K::ValueParameter).nth(i) else { return vec![] };
        t.child(v, K::DestructuringDeclaration).map(|d| self.entries(file, d)).unwrap_or_default()
    }
    pub fn entries(&self, file: u32, d: u32) -> Vec<String> { use greenlight::kotlin::K; let k = &self.kfs[file as usize]; k.tree.children(d).filter(|&c| k.tree.k(c) == K::DestructuringEntry).map(|c| k.name(c).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default()).collect() }
    pub fn pattern(&mut self, b: &Binding, names: &[String], t: &R, vars: &mut HashMap<u16, Var>) -> Res<String> {
        let Binding::Destructure(ss) = b else { return Err("a destructuring".into()) }; let R::Pair(a, c) = t else { return Err(format!("a destructured {}", self.rs(t, ""))) };
        let mut out = Vec::new(); for (i, s) in ss.iter().enumerate() { let t = [a, c].get(i).ok_or("a third component")?.as_ref().clone(); match s { Some(s) => { let n = self.fresh(names.get(i).map(|s| s.as_str()).unwrap_or("x")); vars.insert(*s, Var { name: n.clone(), t }); out.push(n) } None => out.push("_".into()) } }
        while out.len() < 2 { out.push("_".into()) } Ok(format!("({})", out.join(", ")))
    }

    // --- builtins -------------------------------------------------------------------------------------

    fn class_arg(&mut self, x: ExprId) -> Res<Rc<str>> { match self.p.expr(x) { Expr::Get { recv: Recv::Expr(y), name, .. } if self.p.sym(*name) == "java" => self.class_arg(*y), Expr::CallableRef(RefTarget::Class(ClassRef::Psi(c))) => Ok(c.name().into()), _ => Err("a class value".into()) } }
    pub fn place<'b>(params: &[&str], args: &'b [Arg], p: &Program) -> Res<Vec<Option<ExprId>>> { let mut v = vec![None; params.len().max(args.len())]; for (i, a) in args.iter().enumerate() { let k = match a.name { Some(n) => params.iter().position(|q| *q == p.sym(n)).ok_or(format!("the named argument `{}`", p.sym(n)))?, None => i }; v[k] = Some(a.value) } while v.last() == Some(&None) { v.pop(); } Ok(v) }
    fn message(&mut self, x: ExprId) -> Res<String> { let m = self.expr0(x, None)?; let m = if let R::Opt(_) = m.t { self.unwrap(m) } else { m }; if !matches!(m.t, R::Str(_)) { return Err("a message that is not a string".into()); } Ok(if m.place && m.t == R::Str(O::O) { format!("&{}", m.s) } else { m.s }) }
    fn elems(&mut self, args: &[Arg], hint: Option<R>, mutable: bool) -> Res<(Vec<String>, R)> {
        let mut j = R::Open; for a in args { let (y, _) = self.probe(|g| g.expr0(a.value, None)); let t = y?.t; j = self.join(&j, &t, hint.clone())?; }
        if mutable { j = match hint { Some(h) => h, None => j.owned() }; if let R::Str(O::S) = j { j = R::Str(O::O) } } else if let Some(h) = hint { if h == R::Str(O::O) && matches!(j, R::Str(O::O | O::B)) || matches!(j, R::Open) { j = h } }
        if j.has_borrow() { j = j.owned() }
        let v = args.iter().map(|a| self.expr(a.value, Some(&j)).s).collect(); Ok((v, j))
    }
    fn builtin(&mut self, x: ExprId, r: u32, recv: &Recv, safe: bool, args: &[Arg], targs: &[Ty], want: Option<&R>) -> Res<E> {
        let p = self.p; let row = self.row(r); let owner = format!("{:?}", row.owner); let a = Self::place(row.params, args, p).unwrap_or_default();
        let elem = |g: &Self| -> Option<R> { let k = g.known(x, O::O); let w = want.cloned(); [w, k].into_iter().flatten().find_map(|t| match t.inner() { R::List(e, _) | R::Set(e, _) | R::Seq(e) if !format!("{e:?}").contains("Open") => Some((**e).clone()), _ => None }) };
        // Named arguments of a library function, in the order it declares them.
        let sorted: Vec<Arg>; let args = if args.iter().any(|a| a.name.is_some()) && row.name != "joinToString" && a.len() == args.len() && a.iter().all(|x| x.is_some()) { sorted = a.iter().map(|x| Arg { name: None, value: x.unwrap(), spread: false }).collect(); &sorted[..] } else { args };
        if args.iter().any(|a| a.name.is_some()) && row.name != "joinToString" && matches!(recv, Recv::Expr(_)) { return Err(format!("named arguments of {}()", row.name)); }
        if let Recv::Expr(rc) = recv { let rc = self.expr0(*rc, None)?; return if safe { self.safe(rc, |g, it| g.member(x, it, row.name, args, targs, None)) } else { self.member(x, rc, row.name, args, targs, want) }; }
        if let Recv::This(t) = recv { if t.slot == RecvSlot::Extension { let i = self.frames.len() - 1 - t.depth as usize; if let Some(v) = self.frames[i].ext.clone() { let v = e(v.name, v.t).at(); return if safe { self.safe(v, |g, it| g.member(x, it, row.name, args, targs, None)) } else { self.member(x, v, row.name, args, targs, want) }; } } }
        let at = |i: usize| a.get(i).copied().flatten().ok_or("a missing argument".to_string());
        if owner.contains("Entity") {
            let f = match row.name { "from" => "from", "atName" => "at_name", "atPackageOrFirstDecl" => "at_package_or_first_decl", n => return Err(format!("Entity.{n}")) };
            let el = self.expr0(at(0)?, None)?; let el = self.unwrap(el); let R::Node(c) = &el.t else { return Err("an entity of a value that is not an element".into()) };
            if f == "at_name" && !self.is_sub(c, "KtNamedDeclaration") { return Err(format!("Entity.atName of a {c}")); }
            if a.len() > 1 { let o = self.expr0(at(1)?, None)?; return Ok(match o.t { R::Int => e(format!("Entity::from_offset({}, {})", el.s, o.s), R::Entity), R::Node(_) => e(format!("Entity::from_with_signature({}, {})", el.s, o.s), R::Entity), _ => return Err("Entity.from's second argument".into()) }); }
            return Ok(e(format!("Entity::{f}({})", el.s), R::Entity));
        }
        if owner.contains("PsiTreeUtil") {
            let c = self.class_arg(at(1)?)?; let el = self.expr0(at(0)?, None)?;
            return Ok(match row.name {
                "getParentOfType" => { if a.len() > 2 { return Err("PsiTreeUtil.getParentOfType with strict".into()); } if let R::Opt(_) = el.t { return self.safe(el, |_, it| Ok(e(format!("PsiTreeUtil::get_parent_of_type::<{c}>({})", it.s), opt(node(&c))))); } e(format!("PsiTreeUtil::get_parent_of_type::<{c}>({})", el.s), opt(node(&c))) }
                "collectElementsOfType" => { let el = self.unwrap(el); e(format!("PsiTreeUtil::collect_elements_of_type::<{c}>({})", el.s), list(node(&c))) }
                "findChildrenOfType" => { let el = self.unwrap(el); e(format!("PsiTreeUtil::find_children_of_type::<{c}>({})", el.s), list(node(&c))) }
                n => return Err(format!("PsiTreeUtil.{n}")),
            });
        }
        if owner.contains("KtPsiUtil") { return Ok(match row.name { "deparenthesize" => { let y = self.expr(at(0)?, Some(&opt(node("KtExpression")))); e(format!("KtPsiUtil::deparenthesize({})", y.s), opt(node("KtExpression"))) } "safeDeparenthesize" => { let y = self.expr(at(0)?, Some(&node("KtExpression"))); e(format!("KtPsiUtil::safe_deparenthesize({})", y.s), node("KtExpression")) } "isLocal" => { let y = self.expr(at(0)?, Some(&node("KtDeclaration"))); e(format!("KtPsiUtil::is_local({})", y.s), R::Bool) } n => return Err(format!("KtPsiUtil.{n}")) }); }
        match row.name {
            "CodeSmell" => { let i = self.expr0(at(0)?, None)?; let i = self.coerce(i, &R::Issue(O::B))?; let en = self.expr(at(1)?, Some(&R::Entity)); let m = self.message(at(2)?)?; if a.len() > 3 { return Err("CodeSmell with metrics or references".into()); } Ok(e(format!("CodeSmell::new({}, {}, {m})", i.s, en.s), R::Finding)) }
            "Finding" => { let en = self.expr(at(0)?, Some(&R::Entity)); let m = self.message(at(1)?)?; if a.len() > 2 { return Err("Finding with more than an entity and a message".into()); } Ok(e(format!("Finding::new({}, {m})", en.s), R::Finding)) }
            "Issue" => { let (i, d) = (self.message(at(0)?)?, self.message(at(2)?)?); Ok(e(format!("Issue::new({i}, {d})"), R::Issue(O::O))) }
            "Regex" => { let q = self.expr0(at(0)?, None)?; let q = self.sref(q)?; if a.len() > 1 { let o = if let Expr::Call { callee: Callee::Builtin(r), args, .. } = p.expr(at(1)?) { if self.row(*r).name != "setOf" { return Err("Regex with options it cannot read".into()); } let mut v = Vec::new(); for a in args.iter() { let y = self.expr0(a.value, None)?; if y.t != R::X("RegexOption") { return Err("Regex with options it cannot read".into()); } v.push(y.s) } e(v.join(" | "), R::X("RegexOption")) } else { self.expr0(at(1)?, None)? }; if o.t != R::X("RegexOption") { return Err("Regex with a set of options".into()); } return Ok(e(format!("Regex::with_flags({q}, {})", o.s), R::Regex(O::O))); } Ok(e(format!("Regex::new({q})"), R::Regex(O::O))) }
            n @ ("listOf" | "mutableListOf" | "emptyList" | "arrayListOf" | "listOfNotNull") => {
                let el = elem(self); let m = n == "mutableListOf" || n == "arrayListOf";
                if n == "listOfNotNull" { let (v, t) = self.elems(args, el.map(opt), false)?; let t = opt(t); return Ok(e(format!("[{}].filter_not_null()", v.join(", ")), list(t.inner().clone()))); }
                let (v, t) = self.elems(args, el, m)?; Ok(if v.is_empty() { e("Vec::new()", list(t)) } else { e(format!("vec![{}]", v.join(", ")), list(t)) })
            }
            n @ ("setOf" | "mutableSetOf" | "emptySet" | "linkedSetOf" | "hashSetOf") => { let el = elem(self); let (v, t) = self.elems(args, el, n.starts_with("mutable") || n.starts_with("linked"))?; Ok(if v.is_empty() { e("LinkedSet::new()", R::Set(Box::new(t), O::O)) } else { e(format!("set_of([{}])", v.join(", ")), R::Set(Box::new(t), O::O)) }) }
            n @ ("mapOf" | "mutableMapOf" | "emptyMap" | "linkedMapOf") => {
                let kv = [want.cloned(), self.known(x, O::O)].into_iter().flatten().find_map(|t| match t.inner() { R::Map(k, v, _) if !format!("{k:?}{v:?}").contains("Open") => Some(R::Pair(k.clone(), v.clone())), _ => None });
                if args.is_empty() { let Some(R::Pair(k, v)) = kv else { return Err("an empty map of unknown type".into()) }; return Ok(e("LinkedMap::default()", R::Map(k, v, O::O))); }
                let (v, t) = self.elems(args, kv, n != "mapOf")?; let R::Pair(k, w) = t else { return Err("a map of values that are not pairs".into()) }; Ok(e(format!("map_of([{}])", v.join(", ")), R::Map(k, w, O::O)))
            }
            "Pair" => { let (w1, w2) = match want.map(|w| w.inner()) { Some(R::Pair(a, b)) => (Some((**a).clone()), Some((**b).clone())), _ => (None, None) }; let (l, r) = (self.expr(at(0)?, w1.as_ref()), self.expr(at(1)?, w2.as_ref())); Ok(e(format!("({}, {})", l.s, r.s), R::Pair(Box::new(l.t), Box::new(r.t)))) }
            "generateSequence" => {
                if args.len() != 2 { return Err("generateSequence without a seed".into()); }
                if let Expr::Lambda(_) = p.expr(args[0].value) { return Err("generateSequence with a seed function".into()); }
                let el = elem(self); let s = self.expr0(args[0].value, None)?; let t = el.unwrap_or(s.t.inner().clone()); let s = self.coerce(s, &opt(t.clone()))?;
                let (f, _) = self.fnarg(args[1].value, &[t.clone()], Some(&opt(t.clone())))?; Ok(e(format!("generate_sequence({}, {f})", s.s), R::Seq(Box::new(t))))
            }
            "run" if matches!(recv, Recv::None) => { let Expr::Lambda(f) = p.expr(args[0].value) else { return Err("run".into()) }; self.inline(*f, HashMap::new(), want) }
            "config" => Err("`by config` outside a property".into()),
            "valueOrDefault" if self.frames[0].ctor => self.option(args),
            "buildString" if a.len() == 1 => {
                let Expr::Lambda(f) = p.expr(at(0)?) else { return Err("buildString()".into()) }; let Body::Expr(b) = p.funs[*f as usize].body else { return Err("buildString()".into()) }; if self.leaves_closure(b) { return Err("a jump out of a lambda".into()); }
                self.frames.push(Frame { fun: Some(*f), vars: HashMap::new(), this: false, ext: Some(Var { name: "text".into(), t: R::Str(O::M) }), jump: Jump::Inline, ret: None, rets: vec![], ctor: false }); let mut o = String::new(); self.stmt(b, &mut o); self.frames.pop();
                Ok(e(format!("{{\nlet mut text = String::new();\n{o}text\n}}"), R::Str(O::O)).prec(0))
            }
            n => Err(format!("{n}()")),
        }
    }
    /// A scope function's lambda in place: `{ … }`.
    pub fn inline(&mut self, f: FunId, vars: HashMap<u16, Var>, want: Option<&R>) -> Res<E> {
        let Body::Expr(b) = self.p.funs[f as usize].body else { return Err("a lambda the interpreter refuses".into()) };
        self.frames.push(Frame { fun: Some(f), vars, this: false, ext: None, jump: Jump::Inline, ret: None, rets: vec![], ctor: false });
        let mut o = String::new(); let r = self.value(b, want, &mut o); self.frames.pop(); let t = r?; Ok(e(format!("{{\n{}}}", o), t).prec(0))
    }
}
/// `KtElement::from(x)` as an argument whose type says it: `x.into()`.
fn up(s: String, w: &R) -> String { if let R::Node(c) = w { if let Some(x) = s.strip_prefix(&format!("{c}::from(")).and_then(|x| x.strip_suffix(')')) { if x.chars().all(|c| c.is_alphanumeric() || c == '_') { return format!("{x}.into()"); } } } s }
pub const MUTATES: &[&str] = &["add", "addAll", "remove", "removeAt", "removeLast", "removeLastOrNull", "removeAll", "clear", "put", "putAll", "set", "getOrPut", "addFirst", "addLast", "removeFirst"];
fn snake_m(s: &str) -> &'static str { if s == "matches" { "matches" } else { "contains_match_in" } }
fn ident_(s: &str) -> bool { s.chars().all(|c| c.is_alphanumeric() || c == '_') }
impl E { pub fn prec(mut self, p: u8) -> E { self.p = p; self } pub fn at(mut self) -> E { self.place = true; self } }
impl R {
    pub fn has_node(&self) -> bool { match self { R::Node(_) | R::X("FqName" | "Name" | "ImportPath") | R::Str(O::F) => true, R::Proj(_) => false, R::Opt(x) | R::List(x, _) | R::Set(x, _) | R::Seq(x) => x.has_node(), R::Pair(a, b) | R::Map(a, b, _) => a.has_node() || b.has_node(), _ => false } }
    pub fn has_life(&self) -> bool { self.has_node() }
    /// A string borrowed from something local.
    pub fn has_borrow(&self) -> bool { match self { R::Str(O::B | O::M) | R::List(_, O::B | O::M) | R::Set(_, O::B | O::M) => true, R::Opt(x) | R::List(x, _) | R::Set(x, _) | R::Seq(x) => x.has_borrow(), R::Pair(a, b) | R::Map(a, b, _) => a.has_borrow() || b.has_borrow(), _ => false } }
    /// Collections owned, strings left as the file's.
    pub fn owned_text(&self) -> R { match self { R::List(x, _) => R::List(x.clone(), O::O), R::Set(x, _) => R::Set(x.clone(), O::O), r => r.clone() } }
}
#[allow(dead_code)] fn unused(_: HostClass) { let _ = arg; }
