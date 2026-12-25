//! The rows of detekt's API (`Source::Detekt`): constructors, members and constants of `Rule`,
//! `Config`, `Entity`, `Finding` / `CodeSmell`, `Issue`, `Severity`, `Debt`, `RuleSet`,
//! `RuleSetId`, `RuleName` and the `config(...)` delegate, for both API generations.
//!
//! Conventions (what the evaluator must do, `docs/RULESRC.md` section 4.8):
//!
//! - a constructor row of a host superclass (`Rule(config, description)` as the superclass call
//!   of a project rule) is called with `Args::recv` = the object under construction; it stores the
//!   host part in `Obj::base` and also returns it (`Value::Host`), so an evaluator that takes the
//!   returned value instead works the same;
//! - a delegate's `getValue` row is called with `[thisRef, property name as Value::Str]`;
//! - rows read the instance through `Args::recv` (an `Obj` whose `base` is a [`RuleBase`]).
//!
//! A row is `Verified` only where a committed real-detekt output exercises it (the probe goldens
//! `tests/fixtures/rulesrc/_probe`, the end-to-end cases `tests/fixtures/rulesrc/*/expected.xml`) or
//! where detekt's bytecode says what it does (the `doc` names which). Everything else is
//! `Unverified` (listed pending, refused when reached) or `Refused` on purpose.

use super::values::*;
use super::{ConfigNode, ReportAt, Reported, RuleBase};
use crate::rulesrc::allow::{Args, Arity, Evidence, Gens, Host, HostClass, MemberKind, Owner, Row, RowStatus, Source, Table};
use crate::rulesrc::ir::ClassRef;
use crate::rulesrc::spec::{ApiGen, RefusalKind, Stop};
use crate::rulesrc::value::{HostValue, KStr, Res, Unwind, Value};
use crate::yaml::Yaml;
use std::cell::RefCell;
use std::rc::Rc;

const V1_PKG: &str = "io.gitlab.arturbosch.detekt.api";
const V2_PKG: &str = "dev.detekt.api";

fn fail(h: &dyn Host, msg: impl Into<String>) -> Unwind {
    h.stop(Stop::unsupported(msg))
}

/// `v` as a host value of type `T`.
fn host_ref<T: 'static>(v: &Value) -> Option<&T> {
    match v {
        Value::Host(h) => h.as_any().downcast_ref::<T>(),
        _ => None,
    }
}

/// The host part of a rule instance (`Obj::base`).
pub(super) fn base_of(v: &Value) -> Option<Rc<dyn HostValue>> {
    match v {
        Value::Obj(o) => o.base.borrow().clone(),
        _ => None,
    }
}

fn rule_base(b: &Rc<dyn HostValue>) -> Option<&RuleBase> {
    b.as_any().downcast_ref::<RuleBase>()
}

fn this_base(h: &dyn Host, a: &Args<'_>) -> Res<Rc<dyn HostValue>> {
    match base_of(&a.this()) {
        Some(b) if rule_base(&b).is_some() => Ok(b),
        _ => Err(fail(h, "a detekt rule member on a value that is not a rule instance")),
    }
}

fn str_arg(h: &dyn Host, v: &Value, what: &str) -> Res<KStr> {
    match v {
        Value::Str(s) => Ok(s.clone()),
        _ => Err(fail(h, format!("{what} is not a string"))),
    }
}

fn psi_arg(h: &dyn Host, v: &Value, what: &str) -> Res<u32> {
    match v {
        Value::Psi(n) => Ok(*n),
        _ => Err(fail(h, format!("{what} is not a PSI element"))),
    }
}

fn int_arg(h: &dyn Host, v: &Value, what: &str) -> Res<i32> {
    match v {
        Value::Int(i) => Ok(*i),
        _ => Err(fail(h, format!("{what} is not an Int"))),
    }
}

fn config_arg(h: &dyn Host, v: Option<&Value>) -> Res<ConfigNode> {
    match v {
        None => Ok(ConfigNode::empty()),
        Some(v) => match host_ref::<ConfigVal>(v) {
            Some(c) => Ok(c.node.clone()),
            None => Err(fail(h, "a Config argument that is not a detekt Config")),
        },
    }
}

fn host(v: impl HostValue + 'static) -> Value {
    Value::Host(Rc::new(v))
}

// --- options -------------------------------------------------------------------------------------

/// A configuration value as the option's default says it is typed (`valueOrDefault` /
/// `config(default)` read `T` from the YAML node). What detekt would throw for (`ClassCastException`,
/// `IllegalStateException`) is a stop.
fn convert(h: &dyn Host, key: &str, y: &Yaml, default: &Value) -> Res<Value> {
    let bad = || fail(h, format!("option `{key}` is not what its default's type reads"));
    match y {
        Yaml::Null => return Ok(default.clone()),
        Yaml::Map(_) => return Err(bad()),
        _ => {}
    }
    match default {
        Value::Str(_) => y.as_str().map(Value::str).ok_or_else(bad),
        Value::Bool(_) => y.as_bool().map(Value::Bool).ok_or_else(bad),
        Value::Int(_) => y.as_i64().and_then(|i| i32::try_from(i).ok()).map(Value::Int).ok_or_else(bad),
        Value::Long(_) => y.as_i64().map(Value::Long).ok_or_else(bad),
        Value::Double(_) => y.as_str().and_then(|s| s.trim().parse::<f64>().ok()).map(Value::Double).ok_or_else(bad),
        Value::List(l) => {
            let ints = matches!(l.borrow().items.first(), Some(Value::Int(_)));
            let items = match y {
                Yaml::List(_) => y.as_str_list(),
                // 1.x reads a list option also from a comma-separated string (`valueOrDefaultCommaSeparated`).
                Yaml::Scalar(_) if h.gen() == ApiGen::V1 => y.as_str_list(),
                _ => return Err(bad()),
            };
            let mut out = Vec::with_capacity(items.len());
            for s in items {
                out.push(if ints { Value::Int(s.trim().parse::<i32>().map_err(|_| bad())?) } else { Value::str(&s) });
            }
            Ok(Value::list(out))
        }
        _ => Err(fail(h, format!("option `{key}` has a default of a type the shim does not read"))),
    }
}

fn read_option(h: &dyn Host, node: &ConfigNode, key: &str, default: &Value) -> Res<Value> {
    match node.get(key) {
        None => Ok(default.clone()),
        Some(y) => convert(h, key, y, default),
    }
}

/// The node a rule's own options are read from: 2.x `config`; 1.x `ruleSetConfig.subConfig(ruleId)`
/// with `ruleId` the evaluated `issue.id`.
fn rule_options(h: &mut dyn Host, rule: &Value, b: &RuleBase) -> Res<ConfigNode> {
    match b.gen {
        ApiGen::V2 => Ok(b.config.clone()),
        ApiGen::V1 => {
            let issue = h.get_member(rule, "issue")?;
            match host_ref::<IssueVal>(&issue) {
                Some(i) => Ok(b.config.sub(&i.id.to_string_lossy())),
                None => Err(fail(h, "a 1.x rule whose `issue` is not an Issue")),
            }
        }
    }
}

// --- Rule ----------------------------------------------------------------------------------------

fn rule_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let gen = h.gen();
    let config = config_arg(h, a.get(0))?;
    let description = match (gen, a.get(1)) {
        (ApiGen::V2, Some(d)) => Some(str_arg(h, d, "the rule's description")?),
        (ApiGen::V2, None) => return Err(fail(h, "Rule(config) without a description")),
        (ApiGen::V1, _) => {
            if a.get(1).is_some() {
                return Err(fail(h, "a 1.x rule with its own Context"));
            }
            None
        }
    };
    let base: Rc<dyn HostValue> = Rc::new(RuleBase { gen, config, description, findings: RefCell::new(Vec::new()) });
    if let Some(Value::Obj(o)) = &a.recv {
        *o.base.borrow_mut() = Some(base.clone());
    }
    Ok(Value::Host(base))
}

fn rule_description(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let b = this_base(h, &a)?;
    match rule_base(&b).and_then(|r| r.description.clone()) {
        Some(d) => Ok(Value::Str(d)),
        None => Err(fail(h, "description of a rule without one")),
    }
}

fn rule_name(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    // `open val ruleName = RuleName(javaClass.simpleName)`; a project override is found first.
    let this = a.this();
    let name = h.class_name(h.class_of(&this));
    Ok(host(RuleNameVal(KStr::new(&name))))
}

fn rule_id(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    // 1.x `Rule.getRuleId()`: `getIssue().getId()`.
    let issue = h.get_member(&a.this(), "issue")?;
    match host_ref::<IssueVal>(&issue) {
        Some(i) => Ok(Value::Str(i.id.clone())),
        None => Err(fail(h, "a 1.x rule whose `issue` is not an Issue")),
    }
}

fn rule_config(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let b = this_base(h, &a)?;
    let node = rule_base(&b).map(|r| r.config.clone()).unwrap_or_else(ConfigNode::empty);
    Ok(host(ConfigVal { node }))
}

fn rule_report(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    if h.gen() == ApiGen::V1 && (a.get(1).is_some() || a.get(2).is_some()) {
        return Err(fail(h, "report(finding, aliases, ruleSetId): the aliases and rule set are not the configuration's"));
    }
    let b = this_base(h, &a)?;
    let Some(rb) = rule_base(&b) else { return Err(fail(h, "report on a value that is not a rule")) };
    let finding = a.arg(0);
    let Some(f) = host_ref::<FindingVal>(&finding) else { return Err(fail(h, "report of a value that is not a Finding")) };
    let (id, message) = match &f.issue {
        // 1.x: an empty message is reported as the issue's description.
        Some((id, desc)) => (Some(id.to_string_lossy()), if f.message.is_empty() { desc.to_string_lossy() } else { f.message.to_string_lossy() }),
        None => (None, f.message.to_string_lossy()),
    };
    rb.findings.borrow_mut().push(Reported { id, at: f.entity.at.clone(), signature: f.entity.signature, message });
    Ok(Value::Unit)
}

fn nothing(_: &mut dyn Host, _: Args<'_>) -> Res<Value> {
    Ok(Value::Unit)
}

/// `autoCorrect`: false for every rule greenlight runs. alpha.7's getter is
/// `this is AutoCorrectable && (config autoCorrect ?: set autoCorrect ?: true)` and lowering refuses
/// `AutoCorrectable`; alpha.5's (`config autoCorrect ?: false && set autoCorrect ?: true`) and
/// 1.23.8's read a configuration the CLI wraps in `DisabledAutoCorrectConfig` without its
/// autocorrect flag, as the oracle (and every detekt run greenlight stands for) runs it. The
/// configuration probe (`CfgAutoCorrect`, `CfgAutoCorrectFromSet`: `autoCorrect: true` under the
/// rule and its set) reads false in all three releases.
fn rule_auto_correct(_: &mut dyn Host, _: Args<'_>) -> Res<Value> {
    Ok(Value::Bool(false))
}

fn rule_visit(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    // `visit(root) = root.accept(this)`.
    let root = psi_arg(h, &a.arg(0), "the file")?;
    let this = a.this();
    h.accept(root, &this)?;
    Ok(Value::Unit)
}

fn rule_visit_condition(_: &mut dyn Host, _: Args<'_>) -> Res<Value> {
    // `active && shouldRunOnGivenFile(root)`: the engine decided both before the rule ran.
    Ok(Value::Bool(true))
}

fn rule_value_or_default(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let this = a.this();
    let b = this_base(h, &a)?;
    let Some(rb) = rule_base(&b) else { return Err(fail(h, "valueOrDefault on a value that is not a rule")) };
    let key = str_arg(h, &a.arg(0), "the option key")?.to_string_lossy();
    let node = rule_options(h, &this, rb)?;
    read_option(h, &node, &key, &a.arg(1))
}

fn rule_set_config(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    rule_config(h, a)
}

fn rule_aliases_default(_: &mut dyn Host, _: Args<'_>) -> Res<Value> {
    Ok(Value::Set(Rc::new(RefCell::new(Default::default()))))
}

// --- Config --------------------------------------------------------------------------------------

fn config_empty(_: &mut dyn Host, _: Args<'_>) -> Res<Value> {
    Ok(host(ConfigVal { node: ConfigNode::empty() }))
}

fn config_sub(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let node = config_arg(h, a.recv.as_ref())?;
    let key = str_arg(h, &a.arg(0), "the sub-config key")?.to_string_lossy();
    Ok(host(ConfigVal { node: node.sub(&key) }))
}

fn config_value_or_default(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let node = config_arg(h, a.recv.as_ref())?;
    let key = str_arg(h, &a.arg(0), "the option key")?.to_string_lossy();
    read_option(h, &node, &key, &a.arg(1))
}

/// `config(default)` / `config(default) { transform }`.
fn config_delegate(_: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    Ok(host(ConfigPropertyVal { default: a.arg(0), transform: a.get(1).cloned(), cache: RefCell::new(None) }))
}

/// `getValue(thisRef, property)`: the option named like the property, read once per instance.
fn config_get_value(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let this = a.this();
    let Some(p) = host_ref::<ConfigPropertyVal>(&this) else { return Err(fail(h, "getValue on a value that is not a config delegate")) };
    if let Some(v) = p.cache.borrow().clone() {
        return Ok(v);
    }
    let rule = a.arg(0);
    let name = str_arg(h, &a.arg(1), "the property's name")?.to_string_lossy();
    let Some(b) = base_of(&rule) else { return Err(fail(h, "a config delegate read outside a rule instance")) };
    let Some(rb) = rule_base(&b) else { return Err(fail(h, "a config delegate read outside a rule instance")) };
    let node = rule_options(h, &rule, rb)?;
    let mut v = read_option(h, &node, &name, &p.default)?;
    if let Some(t) = &p.transform {
        v = h.invoke(t, &[v])?;
    }
    *p.cache.borrow_mut() = Some(v.clone());
    Ok(v)
}

// --- Entity, Location, Finding -------------------------------------------------------------------

fn entity_from(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let element = psi_arg(h, &a.arg(0), "Entity.from's element")?;
    let second = a.get(1).cloned();
    let (at, signature) = match &second {
        None => (ReportAt::Element { element, offset: 0 }, None),
        Some(Value::Int(off)) => {
            if *off < 0 {
                return Err(fail(h, "Entity.from with a negative offset"));
            }
            (ReportAt::Element { element, offset: *off as u32 }, None)
        }
        // `from(elementToReport, elementForSignature)`.
        Some(Value::Psi(sig)) => (ReportAt::Element { element, offset: 0 }, Some(*sig)),
        Some(v) => match host_ref::<LocationVal>(v) {
            Some(l) if l.line >= 1 && l.col >= 1 => (ReportAt::LineCol { element, line: l.line as u32, col: l.col as u32 }, None),
            _ => return Err(fail(h, "Entity.from with a second argument that is not an offset, a Location or an element")),
        },
    };
    Ok(host(EntityVal { at, signature }))
}

fn entity_at_name(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let decl = psi_arg(h, &a.arg(0), "Entity.atName's declaration")?;
    Ok(host(EntityVal { at: ReportAt::Name { decl }, signature: None }))
}

fn entity_at_package(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    psi_arg(h, &a.arg(0), "Entity.atPackageOrFirstDecl's file")?;
    Ok(host(EntityVal { at: ReportAt::PackageOrFirstDecl, signature: None }))
}

fn source_location_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    Ok(host(SourceLocationVal { line: int_arg(h, &a.arg(0), "line")?, col: int_arg(h, &a.arg(1), "column")? }))
}

fn text_location_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    Ok(host(TextLocationVal { start: int_arg(h, &a.arg(0), "start")?, end: int_arg(h, &a.arg(1), "end")? }))
}

/// `Location(source, endSource, text, path)`.
fn location_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let start = a.arg(0);
    match host_ref::<SourceLocationVal>(&start) {
        Some(s) => Ok(host(LocationVal { line: s.line, col: s.col })),
        None => Err(fail(h, "Location's source is not a SourceLocation")),
    }
}

fn entity_of(h: &dyn Host, v: &Value) -> Res<EntityVal> {
    match host_ref::<EntityVal>(v) {
        Some(e) => Ok(e.clone()),
        None => Err(fail(h, "a finding's entity is not an Entity")),
    }
}

/// 2.x `Finding(entity, message, references, suppressReasons)`.
fn finding_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    if a.get(2).is_some_and(|r| !is_empty_list(r)) || a.get(3).is_some_and(|r| !is_empty_list(r)) {
        return Err(fail(h, "a Finding with references or suppress reasons"));
    }
    let entity = entity_of(h, &a.arg(0))?;
    let message = str_arg(h, &a.arg(1), "the finding's message")?;
    Ok(host(FindingVal { class: HostClass::Finding, issue: None, entity, message }))
}

fn is_empty_list(v: &Value) -> bool {
    matches!(v, Value::List(l) if l.borrow().items.is_empty())
}

/// 1.x `CodeSmell(issue, entity, message, metrics, references)`.
fn code_smell_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    if a.get(3).is_some_and(|r| !is_empty_list(r)) || a.get(4).is_some_and(|r| !is_empty_list(r)) {
        return Err(fail(h, "a CodeSmell with metrics or references"));
    }
    let issue = a.arg(0);
    let Some(i) = host_ref::<IssueVal>(&issue) else { return Err(fail(h, "a CodeSmell whose issue is not an Issue")) };
    let entity = entity_of(h, &a.arg(1))?;
    let message = str_arg(h, &a.arg(2), "the finding's message")?;
    Ok(host(FindingVal { class: HostClass::CodeSmell, issue: Some((i.id.clone(), i.description.clone())), entity, message }))
}

// --- Issue, Severity, Debt -----------------------------------------------------------------------

const SEVERITIES: [&str; 8] = ["CodeSmell", "Style", "Warning", "Defect", "Minor", "Maintainability", "Security", "Performance"];
const DEBTS: [(&str, i32, i32, i32); 3] = [("TWENTY_MINS", 0, 0, 20), ("TEN_MINS", 0, 0, 10), ("FIVE_MINS", 0, 0, 5)];

fn severity_const(_: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    Ok(host(SeverityVal(SEVERITIES[a.data as usize])))
}

fn debt_const(_: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let (_, days, hours, mins) = DEBTS[a.data as usize];
    Ok(host(DebtVal { days, hours, mins }))
}

fn debt_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let int = |i: usize, what: &str| match a.get(i) {
        None => Ok(0),
        Some(v) => int_arg(h, v, what),
    };
    Ok(host(DebtVal { days: int(0, "days")?, hours: int(1, "hours")?, mins: int(2, "mins")? }))
}

fn issue_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    let id = str_arg(h, &a.arg(0), "the issue's id")?;
    let severity = a.arg(1);
    if host_ref::<SeverityVal>(&severity).is_none() {
        return Err(fail(h, "an Issue whose severity is not a Severity"));
    }
    let description = str_arg(h, &a.arg(2), "the issue's description")?;
    let debt = a.arg(3);
    if host_ref::<DebtVal>(&debt).is_none() {
        return Err(fail(h, "an Issue whose debt is not a Debt"));
    }
    Ok(host(IssueVal { id, severity, description, debt }))
}

fn issue_id(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    match host_ref::<IssueVal>(&a.this()) {
        Some(i) => Ok(Value::Str(i.id.clone())),
        None => Err(fail(h, "id of a value that is not an Issue")),
    }
}

fn issue_description(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    match host_ref::<IssueVal>(&a.this()) {
        Some(i) => Ok(Value::Str(i.description.clone())),
        None => Err(fail(h, "description of a value that is not an Issue")),
    }
}

// --- RuleSet, RuleSetId, RuleName ----------------------------------------------------------------

fn rule_set_id_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    Ok(host(RuleSetIdVal(str_arg(h, &a.arg(0), "the rule set id")?)))
}

fn rule_name_new(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    Ok(host(RuleNameVal(str_arg(h, &a.arg(0), "the rule name")?)))
}

fn rule_set_new(_: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    Ok(host(RuleSetVal { id: a.arg(0), rules: a.arg(1) }))
}

fn rule_set_id_value(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    match host_ref::<RuleSetIdVal>(&a.this()) {
        Some(v) => Ok(Value::Str(v.0.clone())),
        None => Err(fail(h, "value of a value that is not a RuleSetId")),
    }
}

fn rule_name_value(h: &mut dyn Host, a: Args<'_>) -> Res<Value> {
    match host_ref::<RuleNameVal>(&a.this()) {
        Some(v) => Ok(Value::Str(v.0.clone())),
        None => Err(fail(h, "value of a value that is not a RuleName")),
    }
}

// --- registration --------------------------------------------------------------------------------

use RowStatus::{Refused, Unverified, Verified};

struct R {
    owner: Owner,
    name: &'static str,
    kind: MemberKind,
    arity: Arity,
    params: &'static [&'static str],
    gens: Gens,
    status: RowStatus,
    f: crate::rulesrc::allow::BuiltinFn,
    data: u32,
    doc: &'static str,
}

fn r(owner: HostClass, name: &'static str, kind: MemberKind, arity: Arity, f: crate::rulesrc::allow::BuiltinFn, status: RowStatus, doc: &'static str) -> R {
    R { owner: Owner::Class(ClassRef::Host(owner)), name, kind, arity, params: &[], gens: Gens::Both, status, f, data: 0, doc }
}

impl R {
    fn params(mut self, p: &'static [&'static str]) -> R {
        self.params = p;
        self
    }

    fn gens(mut self, g: ApiGen) -> R {
        self.gens = Gens::Only(g);
        self
    }

    fn data(mut self, d: u32) -> R {
        self.data = d;
        self
    }

    fn top(mut self, pkg: &'static str) -> R {
        self.owner = Owner::TopLevel(pkg);
        self
    }

    fn add(self, t: &mut Table) {
        let top = matches!(self.owner, Owner::TopLevel(_));
        let evidence = if self.status == Verified { Evidence::Probe } else { Evidence::None };
        t.add(Row {
            source: Source::Detekt,
            owner: self.owner,
            name: self.name,
            kind: self.kind,
            arity: self.arity,
            params: self.params,
            extension: false,
            import: if top { if let Owner::TopLevel(p) = self.owner { Some(p) } else { None } } else { None },
            gens: self.gens,
            status: self.status,
            evidence,
            inline: false,
            f: self.f,
            data: self.data,
            doc: self.doc,
            implicit: None,
        });
    }
}

/// Register the API's rows for both generations.
pub fn register(t: &mut Table) {
    use HostClass as H;
    use MemberKind::*;
    let a = Arity::exactly;
    let v2 = ApiGen::V2;
    let v1 = ApiGen::V1;

    // Rule.
    r(H::Rule, "Rule", Constructor, Arity::range(2, 3), rule_new, Verified, "2.x Rule(config, description, url?): the instance's host part (probe goldens, element-x-style)").params(&["config", "description", "url"]).gens(v2).add(t);
    r(H::Rule, "Rule", Constructor, Arity::range(0, 2), rule_new, Verified, "1.x Rule(ruleSetConfig = Config.empty): the rule set's config (v1-module, probe goldens)").params(&["ruleSetConfig", "ruleContext"]).gens(v1).add(t);
    r(H::Rule, "description", Property, a(0), rule_description, Verified, "2.x: the constructor's description (element-x-style)").gens(v2).add(t);
    r(H::Rule, "ruleName", Property, a(0), rule_name, Verified, "2.x: RuleName(javaClass.simpleName) unless overridden (suppress-config)").gens(v2).add(t);
    r(H::Rule, "config", Property, a(0), rule_config, Verified, "2.x: the rule's own config node (probe goldens ProbeOptions)").gens(v2).add(t);
    // 2.x `Rule.report(Finding)` only (alpha.5 and alpha.7 `javap`): a call with two arguments is a project extension
    // (`fun Rule.report(element, message)`), not this member (differential gate, apk-analyzer).
    r(H::Rule, "report", Method, a(1), rule_report, Verified, "2.x: report(finding) records the finding; @Suppress, excludes, severity and the baseline are the engine's").params(&["finding"]).gens(v2).add(t);
    r(H::Rule, "report", Method, Arity::range(1, 3), rule_report, Verified, "1.x: records the finding; @Suppress, excludes, severity and the baseline are the engine's").params(&["finding", "aliases", "ruleSetId"]).gens(v1).add(t);
    r(H::Rule, "preVisit", Method, a(1), nothing, Verified, "default: nothing (probe ProbeVisitOrder)").add(t);
    r(H::Rule, "postVisit", Method, a(1), nothing, Verified, "default: nothing (probe ProbeVisitOrder)").add(t);
    r(H::Rule, "visit", Method, a(1), rule_visit, Verified, "default: root.accept(this) (probe ProbeVisitOrder)").add(t);
    r(H::Rule, "visitCondition", Method, a(1), rule_visit_condition, Verified, "1.x default: the engine decided active and scope (v1-module Condition)").gens(v1).add(t);
    r(H::Rule, "valueOrDefault", Method, a(2), rule_value_or_default, Verified, "1.x: reads ruleSetConfig.subConfig(issue.id) (v1-module Options)").params(&["key", "default"]).gens(v1).add(t);
    r(H::Rule, "ruleId", Property, a(0), rule_id, Verified, "1.x: `final val ruleId get() = issue.id` (detekt's bytecode; config probe)").gens(v1).add(t);
    r(H::Rule, "ruleSetConfig", Property, a(0), rule_set_config, Unverified, "1.x: the rule set's config node").gens(v1).add(t);
    r(H::Rule, "defaultRuleIdAliases", Property, a(0), rule_aliases_default, Unverified, "1.x default: emptySet(); an override is read from the source (RuleSpec::default_aliases)").gens(v1).add(t);
    r(H::Rule, "autoCorrect", Property, a(0), rule_auto_correct, Verified, "false: AutoCorrectable is refused, and detekt runs without its autocorrect flag (config probe CfgAutoCorrect, all three releases); a mutation behind it is a run-time stop").add(t);

    // Config and its delegates.
    r(H::Config, "empty", Constant, a(0), config_empty, Verified, "Config.empty (the 1.x template's default argument)").add(t);
    r(H::Config, "valueOrDefault", Method, a(2), config_value_or_default, Verified, "2.x: member (alpha.5) or extension (alpha.7); element-x-style").params(&["key", "default"]).add(t);
    r(H::Config, "subConfig", Method, a(1), config_sub, Unverified, "the node under a key").add(t);
    r(H::ConfigProperty, "getValue", Method, a(2), config_get_value, Verified, "the property's name is the key, read once per instance (probe ProbeOptions, element-x-style)").add(t);
    r(H::ConfigProperty, "config", Function, a(1), config_delegate, Verified, "config(default): 2.x").params(&["defaultValue"]).gens(v2).top(V2_PKG).add(t);
    r(H::ConfigProperty, "config", Function, a(1), config_delegate, Verified, "config(default): 1.x (comma-separated lists too)").params(&["defaultValue"]).gens(v1).top(V1_PKG).add(t);
    r(H::ConfigProperty, "config", Function, a(2), config_delegate, Verified, "2.x config(default) { transform }: the transform runs on the configured value or the default, once per instance (probe ProbeOptionsTransform)").params(&["defaultValue", "transform"]).top(V2_PKG).gens(v2).add(t);
    r(H::ConfigProperty, "config", Function, a(2), config_delegate, Verified, "1.x config(default) { transform }: the transform runs on the configured value or the default, once per instance").params(&["defaultValue", "transform"]).top(V1_PKG).gens(v1).add(t);

    // Entity and locations.
    r(H::Entity, "from", Static, Arity::range(1, 2), entity_from, Verified, "Entity.from(element, offset = 0): the element's PSI start (KDoc and comments bound to it included) plus offset; from(e, sigElement) from detekt's bytecode").params(&["element", "offset"]).add(t);
    r(H::Entity, "atName", Static, a(1), entity_at_name, Verified, "Entity.atName(d) = from(d.nameIdentifier ?: d, d)").add(t);
    r(H::Entity, "atPackageOrFirstDecl", Static, a(1), entity_at_package, Verified, "the package directive, else the file's first child, else the file; signature of the file").add(t);
    r(H::SourceLocation, "SourceLocation", Constructor, a(2), source_location_new, Unverified, "SourceLocation(line, column)").add(t);
    r(H::TextLocation, "TextLocation", Constructor, a(2), text_location_new, Unverified, "TextLocation(start, end)").add(t);
    r(H::Location, "Location", Constructor, a(4), location_new, Unverified, "Location(source, endSource, text, path): only the start is read").add(t);

    // Findings.
    r(H::Finding, "Finding", Constructor, a(2), finding_new, Verified, "2.x Finding(entity, message): element-x-style, probe goldens").params(&["entity", "message"]).gens(v2).add(t);
    r(H::Finding, "Finding", Constructor, Arity::range(3, 4), finding_new, Unverified, "2.x Finding(entity, message, references, suppressReasons)").params(&["entity", "message", "references", "suppressReasons"]).gens(v2).add(t);
    r(H::CodeSmell, "CodeSmell", Constructor, a(3), code_smell_new, Verified, "1.x CodeSmell(issue, entity, message): v1-module, probe goldens; an empty message is the issue's description").params(&["issue", "entity", "message"]).gens(v1).add(t);
    r(H::CodeSmell, "CodeSmell", Constructor, Arity::range(4, 5), code_smell_new, Unverified, "1.x CodeSmell(issue, entity, message, metrics, references)").params(&["issue", "entity", "message", "metrics", "references"]).gens(v1).add(t);
    r(H::CorrectableCodeSmell, "CorrectableCodeSmell", Constructor, Arity::range(4, 6), nothing, Refused(RefusalKind::PsiMutation), "autocorrect is refused").gens(v1).add(t);

    // Issue, Severity, Debt (1.x).
    r(H::Issue, "Issue", Constructor, a(4), issue_new, Verified, "1.x Issue(id, severity, description, debt): v1-module, probe goldens").params(&["id", "severity", "description", "debt"]).gens(v1).add(t);
    r(H::Issue, "id", Property, a(0), issue_id, Verified, "1.x: the constructor's id (`data class Issue`; config probe `$ruleId`)").gens(v1).add(t);
    r(H::Issue, "description", Property, a(0), issue_description, Verified, "1.x: the constructor's description (`data class Issue`, detekt's bytecode)").gens(v1).add(t);
    for (i, name) in SEVERITIES.iter().enumerate() {
        r(H::Severity, name, Constant, a(0), severity_const, Verified, "1.x Severity entry (v1-module, probe goldens)").gens(v1).data(i as u32).add(t);
    }
    for (i, (name, ..)) in DEBTS.iter().enumerate() {
        r(H::Debt, name, Constant, a(0), debt_const, Verified, "1.x Debt constant (v1-module, probe goldens)").gens(v1).data(i as u32).add(t);
    }
    r(H::Debt, "Debt", Constructor, Arity::range(0, 3), debt_new, Verified, "1.x Debt(days, hours, mins), positional and named (v1-module probe: Debt(0, 0, 5), Debt(mins = 5); the real detekt accepts them and reports the same)").params(&["days", "hours", "mins"]).gens(v1).add(t);

    // RuleSet, RuleSetId, RuleName.
    r(H::RuleSetId, "RuleSetId", Constructor, a(1), rule_set_id_new, Verified, "2.x RuleSetId(value): every 2.x provider").gens(v2).add(t);
    r(H::RuleSetId, "value", Property, a(0), rule_set_id_value, Verified, "2.x: the wrapped id (`@JvmInline value class RuleSetId(val value: String)`, detekt's bytecode)").gens(v2).add(t);
    r(H::RuleName, "RuleName", Constructor, a(1), rule_name_new, Verified, "2.x RuleName(value): element-x-style").gens(v2).add(t);
    r(H::RuleName, "value", Property, a(0), rule_name_value, Verified, "2.x: suppress-config reports ruleName.value").gens(v2).add(t);
    r(H::RuleSet, "RuleSet", Constructor, a(2), rule_set_new, Verified, "RuleSet(id, rules): every provider").params(&["id", "rules"]).add(t);
}
