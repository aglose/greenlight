//! `StringBuilder` and `buildString`: a builder is a host value over UTF-16 units.

use super::util::*;
use super::{ctor, mem, prop, top, TEXT};
use crate::rulesrc::allow::{Args, BuiltinClass as B, Host, Table};
use crate::rulesrc::ir::ClassRef;
use crate::rulesrc::value::{HostValue, KStr, Res, StateSink, Value};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

pub struct SbVal {
    pub u: RefCell<Vec<u16>>,
}

impl HostValue for SbVal {
    fn class(&self) -> ClassRef {
        ClassRef::Builtin(B::StringBuilder)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn to_kstring(&self) -> Option<KStr> {
        Some(KStr::from_units(&self.u.borrow()))
    }

    fn shared_state(&self, s: &mut dyn StateSink) {
        s.mutable();
        let u = self.u.borrow();
        s.data(u.len() as u64);
        u.iter().for_each(|&c| s.data(c as u64));
    }
}

fn new_sb(u: Vec<u16>) -> Value {
    Value::Host(Rc::new(SbVal { u: RefCell::new(u) }))
}

fn the_sb<'a>(h: &dyn Host, a: &'a Args<'_>, what: &str) -> Res<&'a SbVal> {
    match this(h, a, what)? {
        Value::Host(o) => o.as_any().downcast_ref::<SbVal>().ok_or_else(|| unsup(h, format!("{what}: not a StringBuilder"))),
        _ => Err(unsup(h, format!("{what}: not a StringBuilder"))),
    }
}

fn sb_ctor(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    match a.get(0) {
        None | Some(Value::Int(_)) => Ok(new_sb(vec![])),
        Some(v) => Ok(new_sb(kstr(h, &v.clone(), "StringBuilder")?.units().into_owned())),
    }
}

fn append_value(h: &mut dyn Host, sb: &SbVal, v: &Value) -> Res<()> {
    let s = match v {
        Value::Char(c) => vec![*c],
        other => h.to_kstring(other)?.units().into_owned(),
    };
    if sb.u.borrow().len() + s.len() > h.budgets().size as usize {
        return Err(size_stop(h));
    }
    sb.u.borrow_mut().extend(s);
    Ok(())
}

fn append(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let sb = the_sb(h, &a, "append")?;
    append_value(h, sb, &a.arg(0))?;
    Ok(a.this())
}

fn append_line(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let sb = the_sb(h, &a, "appendLine")?;
    if a.get(0).is_some() {
        append_value(h, sb, &a.arg(0))?;
    }
    sb.u.borrow_mut().push(0x0A);
    Ok(a.this())
}

fn insert(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let sb = the_sb(h, &a, "insert")?;
    let i = int(h, need(h, &a, 0, "insert")?, "insert")?;
    let s = match a.arg(1) {
        Value::Char(c) => vec![c],
        other => h.to_kstring(&other)?.units().into_owned(),
    };
    let n = sb.u.borrow().len();
    if i < 0 || i as usize > n {
        return Err(exc(h, "StringIndexOutOfBoundsException", format!("offset {i}, length {n}")));
    }
    let tail = sb.u.borrow_mut().split_off(i as usize);
    sb.u.borrow_mut().extend(s);
    sb.u.borrow_mut().extend(tail);
    Ok(a.this())
}

fn set_length(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let sb = the_sb(h, &a, "setLength")?;
    let n = int(h, need(h, &a, 0, "setLength")?, "setLength")?;
    if n < 0 {
        return Err(exc(h, "IndexOutOfBoundsException", format!("String index out of range: {n}")));
    }
    if n as u32 > h.budgets().size {
        return Err(size_stop(h));
    }
    sb.u.borrow_mut().resize(n as usize, 0);
    Ok(Value::Unit)
}

fn clear(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    the_sb(h, &a, "clear")?.u.borrow_mut().clear();
    Ok(a.this())
}

fn set_char_at(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let sb = the_sb(h, &a, "setCharAt")?;
    let i = int(h, need(h, &a, 0, "setCharAt")?, "setCharAt")?;
    let c = chr(h, need(h, &a, 1, "setCharAt")?, "setCharAt")?;
    let mut units = sb.u.borrow_mut();
    let n = units.len();
    if i < 0 || i as usize >= n {
        return Err(exc(h, "StringIndexOutOfBoundsException", format!("index {i}, length {n}")));
    }
    units[i as usize] = c;
    Ok(Value::Unit)
}

fn delete_char_at(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let sb = the_sb(h, &a, "deleteCharAt")?;
    let i = int(h, need(h, &a, 0, "deleteCharAt")?, "deleteCharAt")?;
    let n = sb.u.borrow().len();
    if i < 0 || i as usize >= n {
        return Err(exc(h, "StringIndexOutOfBoundsException", format!("index {i},length {n}")));
    }
    sb.u.borrow_mut().remove(i as usize);
    Ok(a.this())
}

fn length(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    Ok(Value::Int(the_sb(h, &a, "length")?.u.borrow().len() as i32))
}

fn build_string(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let f = need(h, &a, a.args.len().saturating_sub(1), "buildString")?.clone();
    let sb = new_sb(vec![]);
    h.invoke_with_receiver(&f, sb.clone(), &[])?;
    let Value::Host(o) = &sb else { unreachable!() };
    Ok(o.to_kstring().map(Value::Str).unwrap_or(Value::Null))
}

pub fn register(t: &mut Table) {
    let sb = &[B::StringBuilder];
    ctor(TEXT, "StringBuilder", 0, 1, sb_ctor).add(t);
    mem(sb, "append", 1, 1, append).d("a Char appends the char; anything else its toString()").add(t);
    mem(sb, "appendLine", 0, 1, append_line).add(t);
    mem(sb, "insert", 2, 2, insert).add(t);
    mem(sb, "setLength", 1, 1, set_length).add(t);
    mem(sb, "clear", 0, 0, clear).add(t);
    mem(sb, "setCharAt", 2, 2, set_char_at).add(t);
    mem(sb, "deleteCharAt", 1, 1, delete_char_at).add(t);
    let _ = (prop, length);
    top(TEXT, "buildString", 1, 2, build_string).inl().add(t);
}
