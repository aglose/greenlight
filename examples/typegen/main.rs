//! typegen CORPUS JAR_V1 JAR_V2 FACADE.tsv OUT: every admitted rule of every module, as Rust over the typed facade.
mod emit; mod lib_; mod member; mod stmt; mod types;
use emit::*;
use greenlight::classpath::Classpath;
use greenlight::kotlin::{KtFile, KtWorkspace, K};
use greenlight::rulesrc::admit::{self, TableRows};
use greenlight::rulesrc::allow::Table;
use greenlight::rulesrc::ir::*;
use greenlight::rulesrc::load::load;
use greenlight::rulesrc::spec::ApiGen;
use greenlight::sem::stub;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;

struct FieldOut { name: String, doc: String, t: R, init: String, deps: BTreeSet<String>, holes: Vec<(String, Pos, String)> }

impl<'a> Gen<'a> {
    /// Every local that is assigned again or whose collection is changed.
    fn scan(&mut self) {
        let p = self.p; for (i, f) in p.funs.iter().enumerate() { if matches!(f.kind, FunKind::Lambda | FunKind::Anonymous) { continue; } if let Body::Expr(b) = f.body { self.scan_in(&mut vec![i as FunId], b) } }
    }
    fn scan_in(&mut self, st: &mut Vec<FunId>, x: ExprId) {
        let p = self.p; let mut k = Vec::new(); admit::expr_children(p, x, &mut k);
        let at = |st: &Vec<FunId>, v: &VarRef| st.len().checked_sub(1 + v.depth as usize).map(|i| (st[i], v.slot));
        match p.expr(x) {
            Expr::Assign { target: LValue::Local(v), .. } | Expr::IncDec { target: LValue::Local(v), .. } | Expr::AugAssign { target: LValue::Local(v), mode: AugMode::Reassign, .. } => { if let Some(q) = at(st, v) { self.assigned.insert(q); } }
            Expr::AugAssign { target: LValue::Local(v), .. } => { if let Some(q) = at(st, v) { self.mutated.insert(q); } }
            Expr::Assign { target: LValue::Index { recv, .. }, .. } => if let Expr::Local(v) = p.expr(*recv) { if let Some(q) = at(st, v) { self.mutated.insert(q); } },
            Expr::Call { callee, recv: Recv::Expr(r), .. } => { let n = match callee { Callee::Method(m) => p.sym(*m), Callee::Builtin(r) => self.table.row(*r).name, _ => "" }; if member::MUTATES.contains(&n) { if let Expr::Local(v) = p.expr(*r) { if let Some(q) = at(st, v) { self.mutated.insert(q); } } } }
            Expr::Call { callee: Callee::Fun(f), args, .. } => for a in args.iter() { if let Expr::Local(v) = p.expr(a.value) { if self.sig(*f).is_ok_and(|s| s.params.iter().any(|t| matches!(t, R::List(_, O::M) | R::Set(_, O::M) | R::Map(_, _, O::M)))) { if let Some(q) = at(st, v) { self.mutated.insert(q); } } } },
            Expr::Lambda(f) => { if let Body::Expr(b) = p.funs[*f as usize].body { st.push(*f); self.scan_in(st, b); st.pop(); } }
            Expr::LocalFun { fun, .. } => { if let Body::Expr(b) = p.funs[*fun as usize].body { st.push(*fun); self.scan_in(st, b); st.pop(); } }
            _ => {}
        }
        for c in k { self.scan_in(st, c) }
    }
    fn ctor(&mut self, factory: Factory) -> Vec<FieldOut> {
        let p = self.p; let mut out: Vec<FieldOut> = Vec::new(); let chain = self.chain(); let mut frames: Vec<Frame> = Vec::new();
        let blank = |vars| Frame { fun: None, vars, this: true, ext: None, jump: Jump::Fun, ret: None, rets: vec![], ctor: true };
        let mut vars: HashMap<u16, Var> = HashMap::new();
        let k = &p.classes[self.class as usize]; let mut first = true;
        // A provider that builds the rule itself: `MyRule(config, patterns)`.
        let mut given: HashMap<u32, ExprId> = HashMap::new(); let mut cfg_slot = None;
        if let Factory::Fun(f) = factory { let fm = &p.funs[f as usize]; let mut b = if let Body::Expr(b) = fm.body { Some(b) } else { None }; while let Some(x) = b { match p.expr(x) { Expr::Block(v) if v.len() == 1 => b = Some(v[0]), Expr::Return { value, .. } => b = *value, _ => break } }
            match b.map(|b| p.expr(b)) { Some(Expr::Call { callee: Callee::Ctor(c), args, .. }) if *c == self.class => { cfg_slot = fm.params.first().map(|q| q.slot); for (i, a) in args.iter().enumerate() { let q = match a.name { Some(n) => k.ctor_params.iter().find(|q| q.name == n), None => k.ctor_params.get(i) }; if let Some(q) = q { given.insert(q.name, a.value); } } } _ => self.holes.push(("a rule built by a function of the provider".into(), k.pos, String::new())) } }
        for q in k.ctor_params.iter() {
            if let Some(&a) = given.get(&q.name) { let mut vs = HashMap::new(); if let Some(s) = cfg_slot { vs.insert(s, Var { name: "config".into(), t: R::Config }); } self.frames = vec![blank(vs)]; first = false; let y = self.expr(a, None); vars.insert(q.slot, Var { name: y.s, t: y.t }); continue; }
            let isc = p.sym(q.name) == "config" || first; first = false;
            if isc && q.default.is_none_or(|d| matches!(self.known(d, O::O), Some(R::Config))) { vars.insert(q.slot, Var { name: "config".into(), t: R::Config }); }
            else if let Some(d) = q.default { self.frames = vec![blank(vars.clone())]; let y = self.expr(d, None); vars.insert(q.slot, Var { name: y.s, t: y.t }); }
            else { self.holes.push(("a constructor parameter nobody gives".into(), k.pos, p.sym(q.name).into())) }
        }
        // Down to detekt's `Rule`: each base's parameters are what the class below passes.
        let mut desc: Option<E> = None;
        for (i, &c) in chain.iter().enumerate() {
            let k = &p.classes[c as usize]; self.frames = vec![blank(vars.clone())]; frames.push(self.frames[0].clone());
            let mut next = HashMap::new();
            if let Some(&b) = chain.get(i + 1) { let bk = &p.classes[b as usize]; for (j, a) in k.super_args.iter().enumerate() { let q = match a.name { Some(n) => bk.ctor_params.iter().find(|q| q.name == n), None => bk.ctor_params.get(j) }; let y = self.expr(a.value, None); if let Some(q) = q { next.insert(q.slot, Var { name: y.s, t: y.t }); } } for q in bk.ctor_params.iter() { if !next.contains_key(&q.slot) { if let Some(d) = q.default { self.frames = vec![blank(next.clone())]; let y = self.expr(d, None); next.insert(q.slot, Var { name: y.s, t: y.t }); } } } }
            else { for (j, a) in k.super_args.iter().enumerate() { if a.name.map(|n| p.sym(n) == "description").unwrap_or(j == 1) { let h = self.holes.len(); let y = self.expr(a.value, None); if matches!(y.t, R::Str(_)) { desc = Some(y) } self.holes.truncate(h); } } }
            vars = next;
        }
        let h0 = std::mem::take(&mut self.holes);
        if let Some(d) = desc { let y = self.coerce(d, &R::Str(O::O)); if let Ok(y) = y { out.push(FieldOut { name: "description".into(), doc: String::new(), t: R::Str(O::O), init: y.s, deps: BTreeSet::new(), holes: vec![] }); self.fields.insert("description".into(), R::Str(O::O)); } }
        for (i, &c) in chain.iter().enumerate().rev() {
            let k = &p.classes[c as usize]; self.frames = vec![frames[i].clone()];
            for st in k.init.iter() {
                self.ctor_reads.clear(); self.holes.clear();
                let (f, y) = match st {
                    InitStep::Field { field, init } => { let f = &k.fields[*field as usize]; let decl = self.field_type(c, p.sym(f.name)); (f, self.expr0(*init, decl.as_ref()).and_then(|y| { if let (true, Some(d)) = (f.mutable, &decl) { return self.coerce(y, d); } let t = self.stored(y.t.clone(), Some(*init)); let t = decl.unwrap_or(t).owned(); self.coerce(y, &t) })) }
                    InitStep::Delegate { field, delegate } => { let f = &k.fields[*field as usize]; let n = p.sym(f.name).to_string(); (f, self.delegate(&n, *delegate)) }
                    InitStep::Block(b) => { self.hole(*b, "an init block".into()); out.push(FieldOut { name: "<init>".into(), doc: String::new(), t: R::Unit, init: String::new(), deps: BTreeSet::new(), holes: std::mem::take(&mut self.holes) }); continue }
                    _ => continue,
                };
                let n = p.sym(f.name).to_string();
                match y {
                    Ok(y) if y.t.has_node() => { let mut h = vec![]; h.push(("a PSI element in a field".to_string(), k.pos, n.clone())); out.push(FieldOut { name: n.clone(), doc: String::new(), t: y.t.clone(), init: y.s, deps: BTreeSet::new(), holes: h }); self.fields.insert(n.clone(), y.t.clone()); self.ctor_vals.insert(n, y.t); }
                    Ok(y) => { let y = if y.t.has_borrow() || (y.place && !y.t.copy()) { let t = y.t.owned(); self.coerce(y.clone(), &t).unwrap_or(y) } else { y }; let doc = self.field_doc(c, &n); let t = if let R::Str(O::S) = y.t { R::Str(O::S) } else { y.t.clone() }; if t == R::Config { continue; } out.push(FieldOut { name: n.clone(), doc, t: t.clone(), init: y.s, deps: self.ctor_reads.clone(), holes: std::mem::take(&mut self.holes) }); self.fields.insert(n.clone(), t.clone()); self.ctor_vals.insert(n, t); }
                    Err(w) => { self.fields.insert(n.clone(), R::Never); self.ctor_vals.insert(n.clone(), R::Never); out.push(FieldOut { name: n.clone(), doc: String::new(), t: R::Never, init: String::new(), deps: BTreeSet::new(), holes: vec![(w, k.pos, format!("field {n}"))] }); }
                }
            }
        }
        self.holes = h0; self.frames.clear(); out
    }
    fn field_node(&self, c: ClassId, n: &str) -> Option<(u32, u32)> {
        let k = &self.p.classes[c as usize]; let f = k.pos.file as u32; let kf = &self.kfs[f as usize]; let t = kf.tree;
        // The class's own body: the property of that name closest to the class's line.
        let mut best = None; for d in t.descendants(0) { if matches!(t.k(d), K::Class | K::ObjectDeclaration) && kf.start_line(d) as u32 <= k.pos.line { if kf.name(d).is_some_and(|x| x == self.p.sym(k.name).as_bytes()) { best = Some(d) } } }
        let b = best?; t.descendants(b).find(|&d| matches!(t.k(d), K::Property | K::ValueParameter) && kf.name(d).is_some_and(|x| x == n.as_bytes())).map(|d| (f, d))
    }
    pub fn field_type(&self, c: ClassId, n: &str) -> Option<R> { let (f, d) = self.field_node(c, n)?; let t = self.kfs[f as usize].tree; let r = t.child(d, K::TypeReference)?; self.type_ref(f, r, O::O).ok() }
    fn field_doc(&mut self, c: ClassId, n: &str) -> String { let mut o = String::new(); if let Some((f, d)) = self.field_node(c, n) { self.comments_at(f, d, &mut o) } o }
    fn delegate(&mut self, name: &str, d: ExprId) -> Res<E> {
        let Expr::Call { callee: Callee::Builtin(r), args, .. } = self.p.expr(d) else { return Err("a property delegate".into()) };
        match self.row(*r).name {
            "config" => {
                let y = self.expr0(args[0].value, None)?; let y = self.option_of(&lit(name), y)?;
                match args.get(1).map(|a| self.p.expr(a.value)) { None => Ok(y), Some(Expr::Lambda(f)) => { let (pat, vars) = self.lambda_params(*f, &[y.t.clone()])?; let z = self.inline(*f, vars, None)?; let b = z.s.strip_prefix("{\n").and_then(|s| s.strip_suffix('}')).unwrap_or(&z.s).to_string(); Ok(e(format!("{{\nlet {pat} = {};\n{b}}}", y.s), z.t).prec(0)) } Some(_) => { let (f, t) = self.fnarg(args[1].value, &[y.t.clone()], None)?; Ok(e(format!("apply({}, {f})", y.s), t)) } }
            }
            "lazy" => { let Some(Expr::Lambda(f)) = args.first().map(|a| self.p.expr(a.value)) else { return Err("a lazy property".into()) }; let y = self.inline(*f, HashMap::new(), None)?; Ok(y) }
            n => Err(format!("by {n}")),
        }
    }
    fn fun_text(&mut self, f: FunId, hook: Option<&str>) -> String {
        let p = self.p; let fm = &p.funs[f as usize]; let own = fm.owner.is_some_and(|c| self.chain().contains(&c)); let (cx, m) = if hook.is_some() { (true, true) } else { self.effects(f) };
        let head = |g: &mut Self, w: String| { let &(file, n) = &g.lo.fun_nodes[&f]; let _ = n; g.holes.push((w.clone(), Pos { file: file as u16, line: fm.pos.line, col: fm.pos.col }, format!("fun {}", p.sym(fm.name)))); format!("fn {}() {{ todo_convert!({}, \"\") }}\n", g.names.get(&f).cloned().unwrap_or_default(), lit(&w)) };
        let s = match self.sig(f) { Ok(s) => s, Err(w) => return head(self, w) };
        let ret = if hook.is_some() { R::Unit } else { match self.ret_of(f) { Ok(r) => r, Err(w) => return head(self, w) } };
        let n = match hook { Some(h) => h.to_string(), None => self.fname(f) };
        let Body::Expr(b) = fm.body else { return head(self, "a function without a body".into()) };
        let fr = self.fun_frame(f, &s, Some(ret.clone())); self.frames = vec![fr]; self.loops.clear();
        let mut doc = String::new(); let &(file, mut nd) = &self.lo.fun_nodes[&f]; let t = self.kfs[file as usize].tree; if t.k(nd) == K::PropertyAccessor { nd = t.parent_of(nd).unwrap(); } self.comments_at(file, nd, &mut doc);
        // A parameter Kotlin assigns cannot be; a `var` shadow is a local.
        let mut body = String::new(); let r = self.tail(b, &stmt::Tail::Ret, &mut body); let vars = self.frames[0].vars.clone(); let _ = vars; self.frames.clear();
        if let Err(w) = r { let h = self.hole(b, w); body = format!("{}\n", h.s); }
        let lives = s.ext.iter().chain(s.params.iter()).filter(|t| t.has_life() || matches!(t, R::Str(O::B) | R::List(..) | R::Set(..) | R::Map(..))).count() + own as usize + cx as usize;
        let puts = s.params.iter().any(|t| matches!(t, R::List(x, O::M) | R::Set(x, O::M) if x.has_life()));
        let lt = if ret.has_life() && lives != 1 || puts { "'f" } else { "" };
        let mut ps: Vec<String> = Vec::new(); if own { ps.push(if m { "&mut self".into() } else { "&self".into() }) } if cx { ps.push("cx: &mut Cx".into()) }
        if let Some(t) = &s.ext { if *t != R::Rule { ps.push(format!("this: {}", self.rs(t, lt))) } }
        for (i, q) in fm.params.iter().enumerate() { let Some(t) = s.params.get(i) else { continue }; if *t == R::Rule { continue; } let mut n = snake(p.sym(q.name)); if self.taken.contains_key(&n) { n.push('_') } ps.push(format!("{n}: {}", self.rs(t, lt))) }
        format!("{doc}fn {n}{}({}){} {{\n{body}}}\n", if lt.is_empty() { "" } else { "<'f>" }, ps.join(", "), if ret == R::Unit { String::new() } else { format!(" -> {}", self.rs(&ret, lt)) })
    }
    fn global_text(&mut self, n: &str, k: GlobalKey) -> String {
        let (b, file, _) = match self.global_init(k) { Ok(x) => x, Err(_) => return String::new() };
        let mut doc = String::new(); { let t = self.kfs[file as usize].tree; let mut d = self.lo.nodes[b as usize].1; while let Some(q) = t.parent_of(d) { d = q; if t.k(d) == K::Property { break; } } self.comments_at(file, d, &mut doc); }
        let t = self.gtypes.get(&k).cloned().unwrap_or(R::Never);
        self.frames = vec![Frame { fun: None, vars: HashMap::new(), this: false, ext: None, jump: Jump::Fun, ret: None, rets: vec![], ctor: false }];
        self.gclass = if let GlobalKey::Obj(c, _) = k { Some(c) } else { None }; let y = if let (Some(v), R::List(_, O::B | O::S)) = (self.const_strs(b), &t) { e(format!("&[{}]", v.join(", ")), t.clone()) } else { self.expr(b, Some(&t)) }; self.frames.clear();
        let ty = if let R::Str(O::S) = t { "&str".to_string() } else if let R::List(x, O::B | O::S) = &t { if let R::Str(_) = **x { "&[&str]".into() } else { self.rs(&t, "'static") } } else { self.rs(&t, "'static") };
        if t.copy() { format!("{doc}const {n}: {ty} = {};\n", y.s) } else { format!("{doc}static {n}: LazyLock<{ty}> = LazyLock::new(|| {});\n", y.s) }
    }
    /// One rule's file.
    fn rule(&mut self, entry: &RuleEntry) -> String {
        let p = self.p; let k = &p.classes[self.class as usize]; let name = p.sym(k.name).to_string();
        self.scan(); let mut hooks: Vec<(FunId, String)> = Vec::new();
        for (v, f) in entry.visits.iter() { let n = greenlight::rulesrc::psi::visit::info(self.gen, *v).name; match self.tb.hooks.get(n) { Some((s, _)) => hooks.push((*f, s.clone())), None => self.holes.push((format!("the hook {n}"), k.pos, n.to_string())) } }
        for (h, f) in entry.hooks.iter() { match h { FileHook::PreVisit => hooks.push((*f, "pre_visit".into())), FileHook::Visit => hooks.push((*f, "visit".into())), FileHook::PostVisit => hooks.push((*f, "post_visit".into())), FileHook::VisitCondition => self.holes.push(("the hook visitCondition".into(), k.pos, "visitCondition".into())) } }
        for (f, n) in &hooks { self.names.insert(*f, n.clone()); self.taken.insert(n.clone(), *f); }
        // Function names first: a local may not hide one.
        let mut fields = self.ctor(entry.factory);
        let mut doc = String::new(); if let Some((f, d)) = { let f = k.pos.file as u32; let kf = &self.kfs[f as usize]; let t = kf.tree; t.descendants(0).find(|&d| t.k(d) == K::Class && kf.name(d).is_some_and(|x| x == name.as_bytes())).map(|d| (f, d)) } { self.comments_at(f, d, &mut doc) }
        let mut funs: Vec<(FunId, bool, String)> = Vec::new();
        for (f, n) in &hooks { self.seen.insert(*f); let t = self.fun_text(*f, Some(n)); funs.push((*f, true, t)); }
        while let Some(f) = self.queue.pop() { if hooks.iter().any(|h| h.0 == f) { continue; } let t = self.fun_text(f, None); funs.push((f, false, t)); }
        for (n, t, i) in self.extra.clone() { self.used_fields.insert(n.clone()); fields.push(FieldOut { name: n, doc: String::new(), t, init: i, deps: BTreeSet::new(), holes: vec![] }); }
        // Fields a function reads, and what their values need.
        let mut need: BTreeSet<String> = self.used_fields.clone(); loop { let n = need.len(); for f in &fields { if need.contains(&f.name) { need.extend(f.deps.iter().cloned()) } } if need.len() == n { break; } }
        let mut read: BTreeSet<String> = BTreeSet::new(); for f in &fields { if need.contains(&f.name) { read.extend(f.deps.iter().cloned()) } }
        for f in &fields { if need.contains(&f.name) || f.name == "<init>" { self.holes.extend(f.holes.iter().cloned()) } }
        let mut gs = String::new(); let mut i = 0; let mut gt: Vec<(GlobalKey, String)> = Vec::new(); while i < self.globals.len() { let (n, k) = self.globals[i].clone(); let t = self.global_text(&n, k); gt.push((k, t)); i += 1; }
        let mut ep = String::new(); for (c, n, t) in self.enum_props.clone() { let k = &p.classes[c as usize]; let j = k.ctor_params.iter().position(|q| p.sym(q.name) == n).unwrap(); let mut arms = String::new(); for x in k.entries.iter() { self.frames = vec![Frame { fun: None, vars: HashMap::new(), this: false, ext: None, jump: Jump::Fun, ret: None, rets: vec![], ctor: false }]; self.gclass = Some(c); let y = match x.args.get(j) { Some(a) if a.name.is_none() => self.expr(a.value, Some(&t)).s, _ => { self.holes.push(("an enum entry's argument".into(), k.pos, n.clone())); String::new() } }; let _ = writeln!(arms, "{}::{} => {y},", p.sym(k.name), pascal(p.sym(x.name))); } self.frames.clear(); let _ = writeln!(ep, "\nimpl {} {{\nfn {}(self) -> {} {{\nmatch self {{\n{arms}}}\n}}\n}}", p.sym(k.name), snake(&n), self.rs(&t, "'static")); }
        while i < self.globals.len() { let (n, k) = self.globals[i].clone(); let t = self.global_text(&n, k); gt.push((k, t)); i += 1; }
        while let Some(f) = self.queue.pop() { let t = self.fun_text(f, None); funs.push((f, false, t)); }
        for (_, t) in gt.iter() { gs.push_str(t) }
        let mut es = String::new(); for c in self.enums.clone() { let k = &p.classes[c as usize]; if self.is_struct(c) { let l = self.struct_life(c); let fs = self.struct_fields(c).unwrap_or_default(); let _ = writeln!(es, "\n#[derive(Clone)]\nstruct {}{} {{\n{}}}", p.sym(k.name), if l { "<'f>" } else { "" }, fs.iter().map(|(n, t)| format!("{}: {},\n", snake(n), self.rs(t, "'f"))).collect::<String>()); continue; } let _ = writeln!(es, "\n#[derive(Clone, Copy, PartialEq, Debug)]\nenum {} {{ {} }}", p.sym(k.name), k.entries.iter().map(|x| pascal(p.sym(x.name))).collect::<Vec<_>>().join(", ")); } es.push_str(&ep);
        let mut o = String::from("use crate::kt::*;\n\n"); o.push_str(&gs); if !gs.is_empty() { o.push('\n') }
        let fs: Vec<&FieldOut> = fields.iter().filter(|f| need.contains(&f.name) && f.name != "<init>").collect(); let keep: Vec<&&FieldOut> = fs.iter().filter(|f| self.used_fields.contains(&f.name)).collect();
        o.push_str(&doc.replace("//!", "//"));
        if keep.is_empty() { let _ = writeln!(o, "pub struct {name};\n"); } else { let _ = writeln!(o, "pub struct {name} {{"); for f in &keep { let _ = writeln!(o, "{}{}: {},", f.doc, snake(&f.name), self.rs(&f.t, "'static")); } o.push_str("}\n\n"); }
        let _ = writeln!(o, "impl {name} {{\npub fn new({}: &Config) -> Self {{", if fs.iter().any(|f| word(&f.init, "config")) { "config" } else { "_config" });
        for f in &fs { if read.contains(&f.name) || !self.used_fields.contains(&f.name) { let _ = writeln!(o, "let {} = {};", snake(&f.name), f.init); } }
        if keep.is_empty() { let _ = writeln!(o, "{name}\n}}"); } else { let _ = writeln!(o, "{name} {{ {} }}\n}}", keep.iter().map(|f| if read.contains(&f.name) { snake(&f.name) } else { format!("{}: {}", snake(&f.name), f.init) }).collect::<Vec<_>>().join(", ")); }
        funs.sort_by_key(|(f, ..)| { let q = p.funs[*f as usize].pos; (q.file, q.line, q.col) });
        let own = |f: FunId| p.funs[f as usize].owner.is_some_and(|c| self.chain().contains(&c));
        for (_, _, t) in funs.iter().filter(|x| !x.1 && own(x.0)) { o.push('\n'); o.push_str(t); } o.push_str("}\n\n");
        let _ = writeln!(o, "impl DetektRule for {name} {{"); let mut first = true; for (_, _, t) in funs.iter().filter(|x| x.1) { if !first { o.push('\n') } first = false; o.push_str(t); } o.push_str("}\n"); o.push_str(&es);
        for (_, _, t) in funs.iter().filter(|x| !x.1 && !own(x.0)) { o.push('\n'); o.push_str(t); }
        o
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let corpus = PathBuf::from(&a[0]); let out = PathBuf::from(&a[4]);
    let mut tb = Tables { members: HashMap::new(), hooks: HashMap::new(), classes: HashSet::new() };
    for l in std::fs::read_to_string(&a[3]).unwrap().lines() { let f: Vec<&str> = l.split('\t').collect(); if f[0] == "M" { tb.members.insert((f[1].into(), f[2].into()), (f[3].into(), f[4].into())); } else if f[0] == "H" { tb.hooks.insert(f[1].into(), (f[2].into(), f[3].into())); } }
    let mut repos: Vec<PathBuf> = std::fs::read_dir(&corpus).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(); repos.sort();
    if let Some(o) = std::env::var_os("ONLY") { repos.retain(|r| r.file_name().unwrap().to_string_lossy().contains(&*o.to_string_lossy())); }
    let (mut idx, mut hs) = (String::new(), String::new()); let table = Table::global(); let mut n = [0usize; 3]; let mut names: HashSet<String> = HashSet::new(); let mut orac: BTreeSet<(String, String)> = BTreeSet::new();
    for root in &repos {
        // MODULES.txt names the rule modules, one folder a line. Without it, source mode looks for them in the whole project.
        let dirs: Vec<String> = std::fs::read_to_string(root.join("MODULES.txt")).unwrap_or(".".into()).lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let l = load(root, &dirs); let rn = root.file_name().unwrap().to_string_lossy().to_string();
        for (m, module) in l.inventory.modules.iter().enumerate() {
            let lo = &l.modules[m].lowered; let p = &lo.program; if !l.modules[m].sets.iter().any(|s| s.rules.iter().any(|r| r.admitted())) { continue; }
            let texts: Vec<Vec<u8>> = p.files.iter().map(|f| std::fs::read(root.join(&**f)).unwrap_or_default()).collect(); let ws: Vec<KtWorkspace> = texts.iter().map(|s| { let mut w = KtWorkspace::default(); w.parse(s); w }).collect();
            let kfs: Vec<KtFile> = p.files.iter().zip(&texts).zip(&ws).map(|((n, s), w)| KtFile::new(n, s, &w.lexed, &w.tree)).collect(); let jar = if p.gen == Some(ApiGen::V1) { &a[1] } else { &a[2] };
            let stubs = || kfs.iter().enumerate().map(|(i, f)| stub::extract(f, i as u32)).collect::<Vec<_>>(); let w1 = stub::World::build(stubs(), Classpath::open(&jar.split(':').map(PathBuf::from).collect::<Vec<_>>()), true); let w0 = stub::World::build(stubs(), Classpath::open(&[]), false);
            let sts: HashSet<ClassId> = p.classes.iter().enumerate().filter(|(_, k)| k.kind == ClassKind::Class).map(|(i, _)| i as ClassId).collect(); emit::STRUCTS.with(|s| *s.borrow_mut() = sts); let ty = types::types(p, lo, &kfs, &w1, &w0); let key = format!("{}_{m}", rn.to_lowercase().replace(['-', '.'], "_"));
            for (s, set) in module.rule_sets.iter().enumerate() { for (r, spec) in set.rules.iter().enumerate() {
                let rl = &l.modules[m].sets[s].rules[r]; let Some(entry) = rl.entry.as_ref().filter(|_| rl.admitted()) else { continue }; n[0] += 1; let id = spec.shown_id().to_string();
                let (_, _, tr) = admit::trace_rule(p, &TableRows(table), entry.class, spec.api, entry.factory);
                let mut lines: BTreeSet<(u16, u32)> = BTreeSet::new(); let mut add = |f: u32, n: u32| { let k = &kfs[f as usize]; let (a, b) = k.span(n); let s = k.utf8.unwrap_or(""); let l0 = s[..a as usize].matches('\n').count() as u32; for (i, t) in s[a as usize..b as usize].lines().enumerate() { if !t.trim().is_empty() { lines.insert((f as u16, l0 + i as u32)); } } };
                for nd in tr.nodes.iter() { if nd.0 == 'f' { if let Some(&(f, n)) = lo.fun_nodes.get(&(nd.1 as FunId)) { add(f, n) } } }
                { let k = &p.classes[entry.class as usize]; let f = k.pos.file as u32; let kf = &kfs[f as usize]; if let Some(d) = kf.tree.descendants(0).find(|&d| kf.tree.k(d) == K::Class && kf.name(d).is_some_and(|x| x == p.sym(k.name).as_bytes())) { add(f, d) } }
                let mut file = format!("{key}_{}", snake(&id)); let mut again = 2; while !names.insert(file.clone()) { file = format!("{key}_{}_{again}", snake(&id)); again += 1; }
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let cspans = kfs.iter().map(|k| k.lexed.comments.iter().map(|c| (c.start as usize, c.end as usize)).collect()).collect();
                    let mut g = Gen { p, lo, kfs: &kfs, types: &ty, w: &w1, tb: &tb, table, gen: spec.api, class: entry.class, frames: vec![], holes: vec![], used_fields: BTreeSet::new(), fields: BTreeMap::new(), queue: vec![], globals: vec![], enums: vec![], seen: HashSet::new(), rets: HashMap::new(), busy: vec![], gtypes: HashMap::new(), names: HashMap::new(), taken: HashMap::new(), gnames: HashMap::new(), assigned: HashSet::new(), throws: 0, mism: 0, sigs: HashMap::new(), mutated: HashSet::new(), loops: vec![], cspans, used_comments: HashSet::new(), ctor_reads: BTreeSet::new(), ctor_vals: HashMap::new(), gclass: None, gparts: HashMap::new(), extra: vec![], oracle: BTreeSet::new(), enum_props: vec![] };
                    // Names of every function it reaches, before any local is named.
                    for nd in tr.nodes.iter() { if nd.0 == 'f' && !matches!(p.funs[nd.1 as usize].kind, FunKind::Lambda | FunKind::Anonymous | FunKind::Local) { let vis = entry.visits.iter().any(|v| v.1 == nd.1 as FunId) || entry.hooks.iter().any(|v| v.1 == nd.1 as FunId); if !vis { g.fname(nd.1 as FunId); } } }
                    let t = g.rule(entry); let lost = { let mut c = 0; for (f, l) in g.cspans.iter().enumerate() { for (i, q) in l.iter().enumerate() { let ln = kfs[f].utf8.unwrap_or("")[..q.0].matches('\n').count() as u32; if lines.contains(&(f as u16, ln)) && !g.used_comments.contains(&(f as u32, i)) { c += 1 } } } c }; (t, g.holes, g.throws, lost, g.used_comments.len(), g.oracle)
                }));
                let (t, holes, throws, lost, kept, ora) = match res { Ok(x) => x, Err(e) => (String::new(), vec![(format!("generator panic {}", e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()), Pos::default(), String::new())], 0, 0, 0, BTreeSet::new()) };
                orac.extend(ora.into_iter().map(|l| (key.clone(), l))); let rl = t.lines().filter(|l| !l.trim().is_empty()).count();
                let _ = writeln!(idx, "{file}\t{key}\t{rn}\t{}\t{}\t{:?}\t{id}\t{}\t{}\t{}\t{rl}\t{throws}\t{kept}\t{lost}\t{}", dirs.join(" "), set.id.as_deref().unwrap_or("?"), spec.api, p.sym(p.classes[entry.class as usize].name), holes.len(), lines.len(), spec.default_aliases.iter().flatten().cloned().collect::<Vec<_>>().join(","));
                if holes.is_empty() { n[1] += 1 } for (w, pos, t) in &holes { let _ = writeln!(hs, "{file}\t{w}\t{}:{}\t{t}", p.files.get(pos.file as usize).map(|s| s.to_string()).unwrap_or_default(), pos.line); }
                std::fs::write(out.join(if holes.is_empty() { "rules" } else { "holes" }).join(format!("{file}.rs")), t).unwrap();
            } }
        }
    }
    let _ = std::fs::create_dir(out.join("oracle")); for k in orac.iter().map(|x| x.0.clone()).collect::<BTreeSet<_>>() { std::fs::write(out.join("oracle").join(&k), orac.iter().filter(|x| x.0 == k).map(|x| x.1.clone() + "\n").collect::<String>()).unwrap(); }
    std::fs::write(out.join("index.tsv"), idx).unwrap(); std::fs::write(out.join("holes.tsv"), hs).unwrap(); println!("rules {} without holes {}", n[0], n[1]);
}
