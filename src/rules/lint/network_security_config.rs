//! lint's `NetworkSecurityConfigDetector`.
//!
//! Source: lint-checks `com/android/tools/lint/checks/NetworkSecurityConfigDetector.java`.
//! Issues:
//! - AcceptsUserCertificates: Allowing User Certificates (xml-local)
//! - InsecureBaseConfiguration: Insecure Base Configuration (xml-local)
//! - NetworkSecurityConfig: Valid Network Security Config File (xml-local)
//! - MissingBackupPin: Missing Backup Pin (xml-local)
//! - PinSetExpiry: Validate <pin-set> expiration attribute (xml-local)
//!
//! The detector looks at every file of an `xml` folder whose root is `<network-security-config>`,
//! whether or not a manifest points at it, and walks it top down; so does this.
//!
//! One thing it keeps between files: the first `<debug-overrides>` it meets in a run of a project
//! (`beforeCheckRootProject` resets it) is checked, and every later one, in that file or any
//! other, is reported as one too many and its content is not looked at. greenlight's threads meet
//! files in no order, so each file's first `<debug-overrides>` is noted as a fact, what there is
//! to say about its content is held back as facts too, and `finish` takes the files of a module
//! in lint's visiting order (`Project::lint_rank`) and reports one or the other.
//!
//! Quirks kept (each is marked where it is):
//! - a `<domain-config>` without `<domain>` is only reported while the document has had no
//!   `<domain>` at all yet (the map of names seen is the document's);
//! - a duplicate `<domain>` where it or the first one has no child node makes lint throw (a
//!   null passed to `getLocation`), which ends the detector's work on the file;
//! - any unknown tag within three edits of an expected one is a "misspelling" (`<key>` of `pin`);
//! - a pin's digest is its first child node, only if that is text (a comment or CDATA section
//!   first makes it "missing"), and must be what Java's basic Base64 decoder accepts;
//! - `<pin-set expiration>` is compared with today's date where greenlight runs (`LocalDate.now()`).

use crate::rules::prelude::*;

pub const IMPLEMENTED: bool = true;

pub static ACCEPTS_USER_CERTIFICATES: RuleMeta = RuleMeta {
    id: "AcceptsUserCertificates",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static INSECURE_BASE_CONFIGURATION: RuleMeta = RuleMeta {
    id: "InsecureBaseConfiguration",
    origin: Origin::Lint,
    set: "Security",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static NETWORK_SECURITY_CONFIG: RuleMeta = RuleMeta {
    id: "NetworkSecurityConfig",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Error,
    default_excludes: &[],
    aliases: &[],
};

pub static MISSING_BACKUP_PIN: RuleMeta = RuleMeta {
    id: "MissingBackupPin",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static PIN_SET_EXPIRY: RuleMeta = RuleMeta {
    id: "PinSetExpiry",
    origin: Origin::Lint,
    set: "Correctness",
    default_active: true,
    severity: Severity::Warning,
    default_excludes: &[],
    aliases: &[],
};

pub static ISSUES: &[&RuleMeta] = &[&ACCEPTS_USER_CERTIFICATES, &INSECURE_BASE_CONFIGURATION, &NETWORK_SECURITY_CONFIG, &MISSING_BACKUP_PIN, &PIN_SET_EXPIRY];
/// Issues of this detector that greenlight does not report, with the reason for each.
pub static UNPORTED: &[(&str, &str)] = &[];

/// A file's first `<debug-overrides>`, at its name.
const DEBUG_OVERRIDES: u16 = 1;
/// A finding inside a file's first `<debug-overrides>`, noted at the element lint reports it
/// about (for suppression): `a` the message, `n` the issue's index in `ISSUES` and lint's line
/// and column (`pack`).
const HELD: u16 = 2;

const VALID_CONFIG_TAGS: &[&str] = &["domain", "trust-anchors", "pin-set", "domain-config"];
const VALID_BASE_TAGS: &[&str] = &["domain-config", "base-config", "debug-overrides"];

pub struct Check {
    /// Today, as a day number (days since 1970-01-01, local time), for `<pin-set expiration>`.
    today: i64,
}

impl Default for Check {
    fn default() -> Check {
        Check { today: today() }
    }
}

impl LintCheck for Check {
    fn issues(&self) -> &'static [&'static RuleMeta] {
        ISSUES
    }

    fn configure(&mut self, cfg: &RuleConfig) {
        self.today = cfg.today.unwrap_or(self.today);
    }

    fn xml_kinds(&self) -> &'static [XmlKind] {
        &[XmlKind::Xml]
    }

    fn wants_xml_file(&self) -> bool {
        true
    }

    fn xml_file(&self, f: &XmlFile, out: &mut Sink) {
        let Some(root) = f.root() else { return };
        if f.name(root) != b"network-security-config" {
            return;
        }
        let mut cx = Cx { f, out, today: self.today, hold: false, domains: Vec::new() };
        let mut base_config = false;
        let mut debug_overrides = false;
        for child in f.children(root) {
            match f.name(child) {
                b"base-config" => {
                    if base_config {
                        cx.at_name(child, "Expecting at most 1 `<base-config>`");
                    } else {
                        base_config = true;
                        if !cx.config(child) {
                            return;
                        }
                        cx.base_config(child);
                    }
                }
                b"debug-overrides" => {
                    if debug_overrides {
                        cx.at_name(child, "Expecting at most 1 `<debug-overrides>`");
                    } else {
                        debug_overrides = true;
                        cx.out.fact(DEBUG_OVERRIDES, child, f.elem(child).name_start, b"", b"", b"", 0);
                        cx.hold = true;
                        let went_on = cx.config(child);
                        cx.hold = false;
                        if !went_on {
                            return;
                        }
                    }
                }
                b"domain-config" => {
                    if !cx.config(child) {
                        return;
                    }
                }
                _ => {
                    if !cx.misspelled_tag(child, VALID_BASE_TAGS) {
                        cx.at_name(child, format!("Unexpected element `<{}>`", f.name_str(child)));
                    }
                }
            }
        }
    }

    fn wants_project(&self) -> bool {
        true
    }

    fn finish(&self, p: &Project, out: &mut ProjectSink) {
        let firsts = p.own(DEBUG_OVERRIDES);
        if firsts.is_empty() {
            return;
        }
        // lint analyses one module at a time; in a module, the first file it visits wins.
        let mut order: Vec<&Fact> = firsts.iter().collect();
        order.sort_by_key(|fact| (p.module(fact.file), p.lint_rank(fact.file)));
        let held = p.own(HELD);
        for (i, fact) in order.iter().enumerate() {
            if i > 0 && p.module(order[i - 1].file) == p.module(fact.file) {
                out.report(&NETWORK_SECURITY_CONFIG, fact, "Expecting at most 1 `<debug-overrides>`");
                continue;
            }
            for h in held.iter().filter(|h| h.file == fact.file) {
                let issue = ISSUES[(h.n >> 48) as usize];
                if !out.suppressed_at(issue, h) {
                    out.report_at(issue, h.file, (h.n >> 24 & 0xFF_FFFF) as u32, (h.n & 0xFF_FFFF) as u32, p.str(h.a));
                }
            }
        }
    }
}

struct Cx<'a, 'f, 'o> {
    f: &'f XmlFile<'a>,
    out: &'o mut Sink,
    today: i64,
    /// Inside the file's first `<debug-overrides>`: findings become facts for `finish`.
    hold: bool,
    /// lint's `seenDomainsToLocations`: the domain names met so far in the document, and whether
    /// each `<domain>` had a first child node (the map's value, which may be null).
    domains: Vec<(Vec<u8>, bool)>,
}

impl<'a> Cx<'a, '_, '_> {
    /// Report about element `e` at lint's line and column.
    fn report(&mut self, issue: &'static RuleMeta, e: u32, (line, col): (u32, u32), msg: impl Into<String>) {
        if self.hold {
            let index = ISSUES.iter().position(|m| std::ptr::eq(*m, issue)).unwrap_or(0) as u64;
            let msg: String = msg.into();
            self.out.fact(HELD, e, self.f.elem(e).start, msg.as_bytes(), b"", b"", index << 48 | (line as u64) << 24 | col as u64);
        } else {
            self.out.report_line_col(issue, e, line, col, msg);
        }
    }

    /// `context.getNameLocation(element)`.
    fn at_name(&mut self, e: u32, msg: impl Into<String>) {
        let at = self.f.line_col(self.f.elem(e).name_start);
        self.report(&NETWORK_SECURITY_CONFIG, e, at, msg);
    }

    /// `context.getValueLocation(attribute)`.
    fn at_value(&mut self, issue: &'static RuleMeta, e: u32, a: &Attr, msg: impl Into<String>) {
        let at = self.f.value_line_col(a);
        self.report(issue, e, at, msg);
    }

    /// `context.getLocation(element.getFirstChild())` for an element that has a child node: a
    /// text or CDATA node where lint puts text nodes; a comment or element at its `<`.
    fn first_child_at(&self, e: u32) -> (u32, u32) {
        let f = self.f;
        match first_child(f, e) {
            Some(FirstChild::Text(n)) => {
                let pos = f.text_location(&n);
                (pos.line, pos.col)
            }
            Some(FirstChild::Markup(off)) => f.line_col(off),
            None => f.line_col(f.elem(e).open_end),
        }
    }

    /// `handleConfigElement`: `<base-config>`, `<domain-config>` or `<debug-overrides>`. False
    /// when lint throws.
    fn config(&mut self, config: u32) -> bool {
        let f = self.f;
        let config_name = f.name_str(config);
        let is_domain_config = config_name == "domain-config";
        let mut trust_anchors = false;
        let mut pin_set = false;
        self.misspelled_attribute(config, "cleartextTrafficPermitted", false);
        for node in f.children(config) {
            match f.name(node) {
                b"domain" => {
                    if !is_domain_config {
                        self.at_name(node, format!("`domain` element not allowed in `{config_name}`"));
                        continue;
                    }
                    self.misspelled_attribute(node, "includeSubdomains", true);
                    let name = domain_name(f, node);
                    let has_child = first_child(f, node).is_some();
                    match self.domains.iter().find(|(d, _)| *d == name) {
                        Some(&(_, first_had_child)) => {
                            // Quirk: `getLocation(null)` throws where either `<domain>` has no
                            // child node, and nothing more is reported for the file.
                            if !has_child || !first_had_child {
                                return false;
                            }
                            let at = self.first_child_at(node);
                            self.report(&NETWORK_SECURITY_CONFIG, node, at, "Duplicate domain names are not allowed");
                        }
                        None => self.domains.push((name, has_child)),
                    }
                }
                b"trust-anchors" => {
                    if trust_anchors {
                        self.at_name(node, "Multiple `<trust-anchors>` elements are not allowed");
                    } else {
                        trust_anchors = true;
                        self.trust_anchors(node);
                    }
                }
                b"domain-config" => {
                    if !is_domain_config {
                        self.at_name(node, format!("Nested `<domain-config>` elements are not allowed in `{config_name}`"));
                    } else if !self.config(node) {
                        return false;
                    }
                }
                b"pin-set" => {
                    if !is_domain_config {
                        self.at_name(node, format!("`pin-set` element not allowed in `{config_name}`"));
                    }
                    if pin_set {
                        self.at_name(node, "Multiple `<pin-set>` elements are not allowed");
                    } else {
                        pin_set = true;
                        self.pin_set(node);
                    }
                }
                // Only misspellings are errors here: new elements may be added.
                _ => {
                    self.misspelled_tag(node, VALID_CONFIG_TAGS);
                }
            }
        }
        // Quirk: the names seen are the document's, not this element's: once any `<domain>` has
        // been met, anywhere before, an empty `<domain-config>` is no longer reported.
        if is_domain_config && self.domains.is_empty() {
            self.at_name(config, "No `<domain>` elements in `<domain-config>`");
        }
        true
    }

    /// `handleBaseConfigElement`: what is checked of a `<base-config>` on top of `config`.
    fn base_config(&mut self, node: u32) {
        let f = self.f;
        if let Some(a) = f.attr(node, b"cleartextTrafficPermitted") {
            if *f.value(a) == *b"true" {
                self.at_value(&INSECURE_BASE_CONFIGURATION, node, a, "Insecure Base Configuration");
            }
        }
        for child in f.children(node) {
            if f.name(child) != b"trust-anchors" {
                continue;
            }
            for certificates in f.children(child) {
                if f.name(certificates) == b"certificates" && f.value_of(certificates, b"src").is_some_and(|v| *v == *b"user") {
                    let at = f.line_col(f.elem(certificates).start);
                    self.report(
                        &ACCEPTS_USER_CERTIFICATES,
                        certificates,
                        at,
                        "The Network Security Configuration allows the use of user certificates in the release version of your app",
                    );
                }
            }
        }
    }

    fn pin_set(&mut self, node: u32) {
        let f = self.f;
        match f.attr(node, b"expiration") {
            Some(a) => match parse_iso_local_date(&f.value(a)) {
                None => self.at_value(&NETWORK_SECURITY_CONFIG, node, a, "Invalid expiration in `pin-set`"),
                Some(day) if day < self.today => self.at_value(&PIN_SET_EXPIRY, node, a, "`pin-set` has already expired"),
                Some(day) if day < self.today + 10 => self.at_value(&PIN_SET_EXPIRY, node, a, "`pin-set` is expiring soon"),
                Some(_) => {}
            },
            None => self.misspelled_attribute(node, "expiration", false),
        }
        let mut pins = 0;
        let mut misspelled = false;
        for child in f.children(node) {
            if f.name(child) != b"pin" {
                misspelled |= self.misspelled_tag(child, &["pin"]);
                continue;
            }
            pins += 1;
            match f.attr(child, b"digest") {
                Some(a) => {
                    if !f.value(a).eq_ignore_ascii_case(b"SHA-256") {
                        self.at_value(&NETWORK_SECURITY_CONFIG, child, a, "Invalid digest algorithm. Supported digests: `SHA-256`");
                    }
                }
                None => self.misspelled_attribute(child, "digest", true),
            }
            // The digest is the element's first child node, and only if that is a text node.
            let digest = match first_child(f, child) {
                Some(FirstChild::Text(n)) if !n.cdata => Some(n),
                _ => None,
            };
            let Some(digest) = digest else {
                let at = f.line_col(f.elem(child).start);
                self.report(&NETWORK_SECURITY_CONFIG, child, at, "Missing pin digest");
                continue;
            };
            let pos = f.text_location(&digest);
            match java_base64_len(&f.node_value(&digest)) {
                Some(32) => {}
                Some(n) => self.report(
                    &NETWORK_SECURITY_CONFIG,
                    child,
                    (pos.line, pos.col),
                    format!("Decoded digest length `{n}` does not match expected length for `SHA-256` of `32`"),
                ),
                None => self.report(&NETWORK_SECURITY_CONFIG, child, (pos.line, pos.col), "Invalid pin digest"),
            }
        }
        // The developer is left to fix the misspellings before the pins are counted.
        if !misspelled {
            if pins == 0 {
                self.at_name(node, "Missing `<pin>` element(s)");
            } else if pins == 1 {
                let at = f.line_col(f.elem(node).name_start);
                self.report(&MISSING_BACKUP_PIN, node, at, "A backup `<pin>` declaration is highly recommended");
            }
        }
    }

    fn trust_anchors(&mut self, node: u32) {
        let f = self.f;
        for child in f.children(node) {
            if f.name(child) != b"certificates" {
                self.misspelled_tag(child, &["certificates"]);
                continue;
            }
            match f.attr(child, b"src") {
                None => self.misspelled_attribute(child, "src", true),
                Some(a) => {
                    let src = f.value(a);
                    if parse_ref(&src).is_none() && *src != *b"user" && *src != *b"system" {
                        self.at_value(
                            &NETWORK_SECURITY_CONFIG,
                            child,
                            a,
                            "Unknown certificates `src` attribute. Expecting `system`, `user` or an @resource value",
                        );
                    }
                }
            }
        }
    }

    /// `checkForTyposInTags`: an unexpected tag that is within three edits of expected ones.
    fn misspelled_tag(&mut self, node: u32, valid: &[&str]) -> bool {
        let f = self.f;
        let tag = f.name_str(node);
        if !valid.iter().any(|v| is_editable_to(v, tag)) {
            return false;
        }
        let mut suggestions: Vec<&str> = valid.iter().copied().filter(|v| is_editable_to(v, tag)).collect();
        let suggestion = match suggestions.len() {
            1 => suggestions[0].to_string(),
            2 => format!("{} or {}", suggestions[0], suggestions[1]),
            // `Lint.formatList(suggestions, -1)`: sorted, comma-separated.
            _ => {
                suggestions.sort_unstable();
                suggestions.join(", ")
            }
        };
        self.at_name(node, format!("Misspelled tag `<{tag}>`: Did you mean `{suggestion}`?"));
        true
    }

    /// `checkForTyposInAttributes`: when the element lacks `name`, each of its attributes (by
    /// qualified name, `xmlns` declarations included) within three edits of it is a misspelling;
    /// with none, a required attribute is missing.
    fn misspelled_attribute(&mut self, node: u32, name: &str, required: bool) {
        let f = self.f;
        if f.attr(node, name.as_bytes()).is_some() {
            return;
        }
        let mut misspelled = false;
        for a in f.attrs(node) {
            let written = String::from_utf8_lossy(f.attr_name(a));
            if is_editable_to(name, &written) {
                let at = f.line_col(a.name_start);
                self.report(&NETWORK_SECURITY_CONFIG, node, at, format!("Misspelled attribute `{written}`: Did you mean `{name}`?"));
                misspelled = true;
            }
        }
        if !misspelled && required {
            self.at_name(node, format!("Missing `{name}` attribute"));
        }
    }
}

/// An element's first child node in lint's DOM.
enum FirstChild {
    /// A text node or a CDATA section (`cdata`).
    Text(TextNode),
    /// A comment or element, at its `<`.
    Markup(u32),
}

/// `element.getFirstChild()`. lint's DOM has no processing-instruction nodes, so those are passed
/// over: an element holding only processing instructions has no child at all (`<domain><?pi?>
/// </domain>` makes a duplicate throw), and text after one is the first child (as is the comment
/// after one).
fn first_child(f: &XmlFile, e: u32) -> Option<FirstChild> {
    let src = f.src;
    let el = f.elem(e);
    let (mut i, end) = (el.open_end as usize, el.content_end as usize);
    while i < end && src[i..end].starts_with(b"<?") {
        i = src[i + 2..end].windows(2).position(|w| w == b"?>").map_or(end, |p| i + 2 + p + 2);
    }
    if i >= end {
        return None;
    }
    if src[i] != b'<' || src[i..end].starts_with(b"<![CDATA[") {
        // `text_nodes` passes over processing instructions as lint's DOM does.
        return f.text_nodes(e).next().map(FirstChild::Text);
    }
    if src[i..end].starts_with(b"<!--") {
        // lint places a comment node at the last `<` before its end (`<!-- a < b -->` at the
        // second).
        let ce = src[i + 4..end].windows(3).position(|w| w == b"-->").map_or(end, |p| i + 4 + p + 3);
        return Some(FirstChild::Markup(src[i..ce].iter().rposition(|&b| b == b'<').map_or(i, |p| i + p) as u32));
    }
    Some(FirstChild::Markup(i as u32))
}

/// `Lint.isEditableTo(s, t, 3)`: the Levenshtein distance of two strings, in UTF-16 units, is
/// at most three.
fn is_editable_to(s: &str, t: &str) -> bool {
    const MAX: usize = 3;
    if s == t {
        return true;
    }
    if s.is_ascii() && t.is_ascii() {
        return s.len().abs_diff(t.len()) <= MAX && levenshtein(s.as_bytes(), t.as_bytes()) <= MAX;
    }
    let s: Vec<u16> = s.encode_utf16().collect();
    let t: Vec<u16> = t.encode_utf16().collect();
    s.len().abs_diff(t.len()) <= MAX && levenshtein(&s, &t) <= MAX
}

fn levenshtein<T: PartialEq>(s: &[T], t: &[T]) -> usize {
    let mut row: Vec<usize> = (0..=s.len()).collect();
    for (j, tc) in t.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = j + 1;
        for (i, sc) in s.iter().enumerate() {
            let above = row[i + 1];
            row[i + 1] = if sc == tc { diagonal } else { 1 + diagonal.min(above).min(row[i]) };
            diagonal = above;
        }
    }
    row[s.len()]
}

/// A `<domain>`'s name: `getTextContent().trim().toLowerCase(Locale.US)`.
fn domain_name(f: &XmlFile, e: u32) -> Vec<u8> {
    let text = f.text_content(e);
    let trimmed = java_trim(&text);
    if trimmed.is_ascii() {
        trimmed.to_ascii_lowercase()
    } else {
        String::from_utf8_lossy(trimmed).to_lowercase().into_bytes()
    }
}

/// The number of bytes `java.util.Base64.getDecoder().decode(text)` returns, or `None` where it
/// throws: a character outside the alphabet (white space included), a lone trailing character,
/// padding that is misplaced, incomplete or followed by anything.
fn java_base64_len(text: &[u8]) -> Option<usize> {
    let n = text.len();
    if n < 2 {
        return if n == 0 { Some(0) } else { None };
    }
    let mut decoded = 0;
    // Characters of the current group of four.
    let mut group = 0;
    let mut i = 0;
    while i < n {
        let b = text[i];
        i += 1;
        if b == b'=' {
            // `=` opening a group is unnecessary padding; `xx=` wants a second `=`.
            if group == 0 {
                return None;
            }
            if group == 2 {
                if i == n || text[i] != b'=' {
                    return None;
                }
                i += 1;
            }
            break;
        }
        if !(b.is_ascii_alphanumeric() || b == b'+' || b == b'/') {
            return None;
        }
        group += 1;
        if group == 4 {
            decoded += 3;
            group = 0;
        }
    }
    match group {
        // A dangling single character.
        1 => return None,
        2 => decoded += 1,
        3 => decoded += 2,
        _ => {}
    }
    if i < n {
        return None;
    }
    Some(decoded)
}

/// `LocalDate.parse(text, DateTimeFormatter.ISO_LOCAL_DATE)` as a day number, or `None` where it
/// throws. The format is strict: a year of four digits, or of five to ten with a `+` in front
/// (and only then), or negative; two-digit month and day; a date that exists.
pub(crate) fn parse_iso_local_date(text: &[u8]) -> Option<i64> {
    let (sign, rest) = match text.first()? {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        _ => (0, text),
    };
    let digits = rest.iter().take(10).take_while(|b| b.is_ascii_digit()).count();
    if digits < 4 || (sign == 0 && digits > 4) || (sign == 1 && digits == 4) {
        return None;
    }
    let mut year: i64 = rest[..digits].iter().fold(0, |y, &b| y * 10 + (b - b'0') as i64);
    if sign == -1 {
        // "Minus zero" is not a year.
        if year == 0 {
            return None;
        }
        year = -year;
    }
    let [b'-', m1, m2, b'-', d1, d2] = rest[digits..] else { return None };
    if ![m1, m2, d1, d2].iter().all(u8::is_ascii_digit) || year.abs() > 999_999_999 {
        return None;
    }
    let month = ((m1 - b'0') * 10 + (m2 - b'0')) as i64;
    let day = ((d1 - b'0') * 10 + (d2 - b'0')) as i64;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let length = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + leap as i64,
        _ => return None,
    };
    if day < 1 || day > length {
        return None;
    }
    Some(epoch_day(year, month, day))
}

/// Days since 1970-01-01 of a date of the proleptic Gregorian calendar.
fn epoch_day(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let year_of_era = y.rem_euclid(400);
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// `LocalDate.now()` as a day number: today where the machine is, not in UTC.
pub(super) fn today() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    (now + utc_offset(now)).div_euclid(86_400)
}

/// The local time zone's offset from UTC at a moment, in seconds, from the C library (which the
/// standard library links anyway; it has no time zones of its own).
#[cfg(unix)]
fn utc_offset(now: i64) -> i64 {
    use std::ffi::{c_char, c_int, c_long};
    #[repr(C)]
    struct Tm {
        sec: c_int,
        min: c_int,
        hour: c_int,
        mday: c_int,
        mon: c_int,
        year: c_int,
        wday: c_int,
        yday: c_int,
        isdst: c_int,
        gmtoff: c_long,
        zone: *const c_char,
    }
    extern "C" {
        fn localtime_r(time: *const c_long, tm: *mut Tm) -> *mut Tm;
    }
    let time = now as c_long;
    let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, year: 0, wday: 0, yday: 0, isdst: 0, gmtoff: 0, zone: std::ptr::null() };
    // SAFETY: `localtime_r` writes one `struct tm` (this layout on Linux, Android, macOS and the
    // BSDs) through the pointer it is given and keeps neither pointer.
    let ok = unsafe { !localtime_r(&time, &mut tm).is_null() };
    if ok {
        tm.gmtoff as i64
    } else {
        0
    }
}

#[cfg(not(unix))]
fn utc_offset(_now: i64) -> i64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(parse_iso_local_date(b"1970-01-01"), Some(0));
        assert_eq!(parse_iso_local_date(b"2000-03-01"), Some(11_017));
        assert_eq!(parse_iso_local_date(b"2024-02-29"), Some(19_782));
        assert_eq!(parse_iso_local_date(b"0000-01-01"), Some(-719_528));
        assert!(parse_iso_local_date(b"+12345-01-01").is_some());
        for bad in ["2023-02-29", "12345-01-01", "+2030-01-01", "2030-1-01", " 2030-01-01", "-0000-01-01", "+9999999999-12-31", "2030-13-01", ""] {
            assert_eq!(parse_iso_local_date(bad.as_bytes()), None, "{bad}");
        }
    }

    #[test]
    fn base64() {
        assert_eq!(java_base64_len(b"7HIpactkIAq2Y49orFOOQKurWxmmSFZhBCoQYcRhJ3Y="), Some(32));
        assert_eq!(java_base64_len(b"7HIpactkIAq2Y49orFOOQKurWxmmSFZhBCoQYcRhJ3Y"), Some(32));
        assert_eq!(java_base64_len(b"AAAA"), Some(3));
        assert_eq!(java_base64_len(b"AA=="), Some(1));
        assert_eq!(java_base64_len(b"AAA="), Some(2));
        for bad in ["A", "AA=", "AAAAA", "AAAA=", "AA==AAAA", "AAA=A", "AA=A", " AAAA", "AA-A"] {
            assert_eq!(java_base64_len(bad.as_bytes()), None, "{bad}");
        }
    }

    #[test]
    fn certificate_sources() {
        // What `ResourceUrl.parse` accepts and rejects, as the `src` check depends on it.
        for ok in ["@raw/x", "?attr/x", "?x", "@+id/x", "@android:raw/x", "@*android:raw/x", "@id/x/y", "@sample/x", "@raw/x:y"] {
            assert!(parse_ref(ok.as_bytes()).is_some(), "{ok}");
        }
        for bad in ["@foo/x", "@raw", "?", "@", "@:raw/x", "?foo/x", " @raw/x", "@null", "@styleable/x", "@public/x", "user"] {
            assert!(parse_ref(bad.as_bytes()).is_none(), "{bad}");
        }
    }

    #[test]
    fn edits() {
        assert!(is_editable_to("pin", "key"));
        assert!(is_editable_to("domain-config", "bain-config"));
        assert!(!is_editable_to("src", "android:src"));
        assert!(!is_editable_to("certificates", "certs"));
    }
}
