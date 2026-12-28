//! Opt-in Java portions of ViewTypeDetector and NotificationTrampolineDetector.
use super::java_source::{self, Token};
use crate::rules::prelude::*;
use std::collections::HashSet;
use std::ops::Range;

pub const IMPLEMENTED: bool = true;
pub static UNPORTED: &[(&str, &str)] = &[];
pub static NOTIFICATION_TRAMPOLINE: RuleMeta = RuleMeta {
    id: "NotificationTrampoline",
    origin: Origin::Lint,
    set: "Performance",
    default_active: false,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};
pub static FIND_VIEW_BY_ID_CAST: RuleMeta = RuleMeta {
    id: "FindViewByIdCast",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: false,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};
pub static ISSUES: &[&RuleMeta] = &[&NOTIFICATION_TRAMPOLINE, &FIND_VIEW_BY_ID_CAST];

#[derive(Default)]
pub struct Check;

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }
    fn wants_project(&self) -> bool {
        true
    }
    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let mut handlers = HashSet::new();
        let mut pending = Vec::new();
        java_source::visit(p, out, |file, src, tokens, out| {
            let java = Java::new(tokens);
            if out.is_enabled(&FIND_VIEW_BY_ID_CAST) {
                java.check_casts(file, src, out);
            }
            if out.is_enabled(&NOTIFICATION_TRAMPOLINE) {
                java.handlers(&mut handlers);
                for (i, call) in tokens.iter().enumerate() {
                    if matches!(
                        call.text,
                        "addAction" | "setContentIntent" | "setFullScreenIntent"
                    ) {
                        if let Some(target) = java.target(i) {
                            if !java_source::suppressed(src, tokens, i, NOTIFICATION_TRAMPOLINE.id) {
                                pending.push((file, call.line, call.col, target));
                            }
                        }
                    }
                }
            }
        });
        for (file, line, col, target) in pending {
            if handlers.contains(&target) {
                let (kind, fq) = target;
                let name = fq.rsplit('.').next().unwrap_or_default();
                out.report_at(&NOTIFICATION_TRAMPOLINE, file, line, col, format!(
                    "This intent launches a `{kind}` (`{name}`) which launches activities; this indirection is bad for performance, and activities should be launched directly from the notification"
                ));
            }
        }
    }
}

struct Java<'a> {
    t: &'a [Token<'a>],
    package: String,
    imports: Vec<String>,
}

impl<'a> Java<'a> {
    fn new(t: &'a [Token<'a>]) -> Self {
        let mut java = Self {
            t,
            package: String::new(),
            imports: Vec::new(),
        };
        for (i, token) in t.iter().enumerate() {
            match token.text {
                "package" | "import" => {
                    let path = t[i + 1..]
                        .iter()
                        .take_while(|v| v.text != ";")
                        .map(|v| v.text)
                        .collect();
                    if token.text == "package" {
                        java.package = path;
                    } else {
                        java.imports.push(path);
                    }
                }
                "{" => break,
                _ => {}
            }
        }
        java
    }

    fn word(&self, i: usize) -> &'a str {
        self.t.get(i).map_or("", |v| v.text)
    }

    fn qualify(&self, name: &str) -> String {
        let first = name.split('.').next().unwrap_or_default();
        if let Some(import) = self
            .imports
            .iter()
            .find(|s| s.rsplit('.').next() == Some(first))
        {
            format!("{import}{}", &name[first.len()..])
        } else if first.starts_with(char::is_lowercase) || self.package.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", self.package)
        }
    }

    fn is_type(&self, end: usize, fq: &str) -> bool {
        let mut start = end;
        while start >= 2 && self.word(start - 1) == "." {
            start -= 2;
        }
        let name: String = self.t[start..=end].iter().map(|v| v.text).collect();
        self.qualify(&name) == fq
            || fq.strip_suffix(&name).is_some_and(|prefix| {
                prefix.ends_with('.') && self.imports.contains(&format!("{prefix}*"))
            })
    }

    // Split only at commas belonging to this call, retaining absolute token indices.
    fn args(&self, open: usize) -> Option<Vec<Range<usize>>> {
        if self.word(open) != "(" {
            return None;
        }
        let close = self.t[open].pair?;
        let mut args = Vec::new();
        let mut start = open + 1;
        let mut i = start;
        while i < close {
            match self.word(i) {
                "(" | "[" | "{" => i = self.t[i].pair?,
                "," => {
                    args.push(start..i);
                    start = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        if start < close {
            args.push(start..close);
        }
        Some(args)
    }

    fn unwrap(&self, mut arg: Range<usize>) -> Range<usize> {
        while !arg.is_empty()
            && self.word(arg.start) == "("
            && self.t[arg.start].pair == Some(arg.end - 1)
        {
            arg = arg.start + 1..arg.end - 1;
        }
        arg
    }

    // ViewTypeDetector.checkMissingCast checks the enclosing call's declared
    // parameter and return types. Erasure to android.view.View is exempt.
    fn check_casts(&self, file: u32, src: &str, out: &mut ProjectSink) {
        for (open, tok) in self.t.iter().enumerate() {
            if open == 0
                || tok.text != "("
                || !tok.pair.is_some_and(|end| self.word(end + 1) == ".")
            {
                continue;
            }
            let Some(args) = self.args(open) else {
                continue;
            };
            for (slot, arg) in args.iter().enumerate() {
                let arg = self.unwrap(arg.clone());
                if !matches!(self.word(arg.start), "findViewById" | "requireViewById")
                    || self.word(arg.start + 1) != "("
                    || self.t[arg.start + 1].pair != Some(arg.end - 1)
                {
                    continue;
                }
                let name = self.word(open - 1);
                let mut declarations = self.t.iter().enumerate().filter_map(|(i, t)| {
                    if t.text != name {
                        return None;
                    }
                    let params = self.args(i + 1)?;
                    let end = self.t[i + 1].pair?;
                    (params.len() == args.len() && self.word(end + 1) == "{")
                        .then(|| (i, params[slot].clone()))
                });
                let Some((decl, param)) = declarations.next() else {
                    continue;
                };
                if declarations.next().is_some()
                    || decl < 5
                    || self.word(decl - 2) != ">"
                    || param.len() != 2
                {
                    continue;
                }
                let Some(left) = self.t[..decl - 2]
                    .iter()
                    .rposition(|v| matches!(v.text, "<" | "{" | ";" | "}"))
                else {
                    continue;
                };
                if self.word(left) != "<" {
                    continue;
                }
                let vars = left + 1..decl - 2;
                let variable = |i: usize| i == left + 1 || self.word(i - 1) == ",";
                if !vars
                    .clone()
                    .any(|i| variable(i) && self.word(i) == self.word(decl - 1))
                {
                    continue;
                }
                let Some(index) = vars
                    .clone()
                    .find(|&i| variable(i) && self.word(i) == self.word(param.start))
                else {
                    continue;
                };
                let end = (index + 1..vars.end)
                    .find(|&i| matches!(self.word(i), "," | "&"))
                    .unwrap_or(vars.end);
                if self.word(index + 1) == "extends" && self.is_type(end - 1, "android.view.View") {
                    continue;
                }
                if java_source::suppressed(src, self.t, arg.start, FIND_VIEW_BY_ID_CAST.id) {
                    continue;
                }
                let call = &self.t[arg.start];
                out.report_at(
                    &FIND_VIEW_BY_ID_CAST,
                    file,
                    call.line,
                    call.col,
                    "Add explicit cast here; won't compile with Java language level 1.8 without it",
                );
            }
        }
    }

    fn handlers(&self, handlers: &mut HashSet<(&'static str, String)>) {
        for (i, token) in self.t.iter().enumerate() {
            if token.text != "class" || self.word(i + 2) != "extends" {
                continue;
            }
            let mut base = i + 3;
            while self.word(base + 1) == "." {
                base += 2;
            }
            let (kind, method, arity) = match self.word(base) {
                "BroadcastReceiver" if self.is_type(base, "android.content.BroadcastReceiver") => {
                    ("BroadcastReceiver", "onReceive", 2)
                }
                "Service" if self.is_type(base, "android.app.Service") => {
                    ("Service", "onStartCommand", 3)
                }
                _ => continue,
            };
            let Some(open) = (base + 1..self.t.len()).find(|&j| self.word(j) == "{") else {
                continue;
            };
            let Some(close) = self.t[open].pair else {
                continue;
            };
            let mut j = open + 1;
            while j < close {
                if self.word(j) == method
                    && self.args(j + 1).is_some_and(|args| args.len() == arity)
                {
                    let body = self.t[j + 1].pair.unwrap() + 1;
                    if self.word(body) == "{" {
                        if let Some(end) = self.t[body].pair {
                            if (body + 1..end).any(|k| {
                                matches!(self.word(k), "startActivity" | "startActivities")
                                    && self.word(k + 1) == "("
                            }) {
                                handlers.insert((kind, self.qualify(self.word(i + 1))));
                            }
                        }
                    }
                }
                if self.word(j) == "{" {
                    j = self.t[j].pair.unwrap_or(close);
                }
                j += 1;
            }
        }
    }

    fn builder(&self, mut i: usize) -> bool {
        const BUILDER: &str = "androidx.core.app.NotificationCompat.Builder";
        while i >= 2 && self.word(i - 1) == "." {
            let receiver = i - 2;
            if self.word(receiver) != ")" {
                // A platform Notification.Builder can shadow an AndroidX
                // builder of the same name in another method.
                return (1..receiver)
                    .rev()
                    .find(|&j| self.word(j) == self.word(receiver) && self.word(j - 1) == "Builder")
                    .is_some_and(|j| self.is_type(j - 1, BUILDER));
            }
            let Some(method) = self.t[receiver].pair.and_then(|o| o.checked_sub(1)) else {
                return false;
            };
            if self.word(method) == "Builder" {
                return self.is_type(method, BUILDER);
            }
            if !self.word(method).starts_with("set") && self.word(method) != "addAction" {
                return false;
            }
            i = method;
        }
        false
    }

    // Follow local assignments within the containing method, stopping at
    // closed sibling scopes. A later write supersedes an earlier constructor.
    fn assigned(&self, name: &str, before: usize) -> Option<usize> {
        let mut j = before;
        while j > 0 {
            j -= 1;
            match self.word(j) {
                "}" => j = self.t[j].pair?,
                "{" if j > 0 && self.word(j - 1) == ")" => {
                    let open = self.t[j - 1].pair?;
                    if open == 0
                        || !matches!(self.word(open - 1), "if" | "while" | "for" | "switch")
                    {
                        break;
                    }
                }
                s if s == name && self.word(j + 1) == "=" && self.word(j + 2) != "=" => {
                    return Some(j + 2)
                }
                _ => {}
            }
        }
        None
    }

    fn target(&self, i: usize) -> Option<(&'static str, String)> {
        if !self.builder(i) {
            return None;
        }
        let args = self.args(i + 1)?;
        let slot = if self.word(i) == "addAction" { 2 } else { 0 };
        let pi = self.unwrap(args.get(slot)?.clone());
        let mut factory = if pi.len() == 1 {
            self.assigned(self.word(pi.start), i)?
        } else {
            pi.start
        };
        while self.word(factory + 1) == "." && self.word(factory) != "PendingIntent" {
            factory += 2;
        }
        if self.word(factory) != "PendingIntent"
            || !self.is_type(factory, "android.app.PendingIntent")
            || self.word(factory + 1) != "."
        {
            return None;
        }
        let kind = match self.word(factory + 2) {
            "getBroadcast" => "BroadcastReceiver",
            "getService" => "Service",
            _ => return None,
        };
        let args = self.args(factory + 3)?;
        if args.len() != 4 {
            return None;
        }
        // Lint only follows a reference here, not an inline new Intent(...).
        let intent = self.unwrap(args[2].clone());
        if intent.len() != 1 {
            return None;
        }
        let new = self.assigned(self.word(intent.start), factory)?;
        if self.word(new) != "new" {
            return None;
        }
        let mut ctor = new + 1;
        while self.word(ctor + 1) == "." {
            ctor += 2;
        }
        if self.word(ctor) != "Intent" || !self.is_type(ctor, "android.content.Intent") {
            return None;
        }
        let args = self.args(ctor + 1)?;
        if !matches!(args.len(), 2 | 4) {
            return None;
        }
        let class = self.unwrap(args.last()?.clone());
        if class.len() < 3 || self.word(class.end - 1) != "class" || self.word(class.end - 2) != "."
        {
            return None;
        }
        let name: String = self.t[class.start..class.end - 2]
            .iter()
            .map(|v| v.text)
            .collect();
        Some((kind, self.qualify(&name)))
    }
}
