//! The part of Kotlin's standard library converted rules use: the same names (snake case), the same results
//! (UTF-16 offsets, insertion-ordered sets, lazy sequences, exceptions that stop the rule).
//! Closures take their element by value, as Kotlin's do.
#![allow(dead_code)]
use greenlight::java;
pub use greenlight::api::psi::prelude::*;
use greenlight::rulesrc::stdlib::strings;
use std::fmt;
use std::ops::Deref;
pub use std::sync::LazyLock;

/// What the converter could not translate: stops the rule if it is reached.
#[macro_export]
macro_rules! todo_convert {
    ($why:expr, $kotlin:expr) => {
        $crate::kt::throw("Unsupported", concat!("not converted: ", $why, ": ", $kotlin))
    };
}

// --- null ----------------------------------------------------------------------------------------

pub trait KtOption<T> {
    /// `x!!`, a smart cast the converter could not write as a pattern.
    fn or_throw(self) -> T;
}
impl<T> KtOption<T> for Option<T> {
    fn or_throw(self) -> T {
        self.unwrap_or_else(|| throw("NullPointerException", "null"))
    }
}
pub trait KtOptionStr<'a> {
    fn or_empty(self) -> &'a str;
}
impl<'a> KtOptionStr<'a> for Option<&'a str> {
    fn or_empty(self) -> &'a str {
        self.unwrap_or("")
    }
}
/// `"$x"` of a nullable value.
pub struct OrNull<T>(Option<T>);
pub fn or_null<T: fmt::Display>(x: Option<T>) -> OrNull<T> {
    OrNull(x)
}
impl<T: fmt::Display> fmt::Display for OrNull<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Some(x) => x.fmt(f),
            None => f.write_str("null"),
        }
    }
}
pub trait KtAny: Sized + Clone {
    fn take_if(self, f: impl FnOnce(Self) -> bool) -> Option<Self> {
        if f(self.clone()) { Some(self) } else { None }
    }
    fn take_unless(self, f: impl FnOnce(Self) -> bool) -> Option<Self> {
        if f(self.clone()) { None } else { Some(self) }
    }
}
impl<T: Clone> KtAny for T {}
/// `a == b` on elements that may be missing.
pub fn same_element<'f>(a: Option<impl Psi<'f>>, b: Option<impl Psi<'f>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => PsiElement::from_node(a.node()) == b,
        (None, None) => true,
        _ => false,
    }
}

// --- Char ----------------------------------------------------------------------------------------

/// A Kotlin `Char`: a UTF-16 unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Char(pub u16);
impl Char {
    pub const fn of(c: char) -> Char {
        Char(c as u32 as u16)
    }
    fn test(self, f: fn(char) -> bool) -> bool {
        char::from_u32(self.0 as u32).is_some_and(f)
    }
    pub fn is_upper_case(self) -> bool {
        self.test(java::is_upper_case)
    }
    pub fn is_lower_case(self) -> bool {
        self.test(java::is_lower_case)
    }
    pub fn is_letter(self) -> bool {
        self.test(java::is_letter)
    }
    pub fn is_digit(self) -> bool {
        self.test(java::is_digit)
    }
    pub fn is_letter_or_digit(self) -> bool {
        self.test(java::is_letter_or_digit)
    }
    pub fn is_whitespace(self) -> bool {
        self.test(java::kotlin_is_whitespace)
    }
    pub fn lowercase(self) -> String {
        self.to_string().lowercase()
    }
    pub fn uppercase(self) -> String {
        self.to_string().uppercase()
    }
    fn single(self, s: String) -> Char {
        let u: Vec<u16> = s.encode_utf16().collect();
        if u.len() == 1 { Char(u[0]) } else { self }
    }
    pub fn lowercase_char(self) -> Char {
        self.single(self.lowercase())
    }
    pub fn uppercase_char(self) -> Char {
        self.single(self.uppercase())
    }
}
impl fmt::Display for Char {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf16_lossy(&[self.0]))
    }
}

// --- String --------------------------------------------------------------------------------------

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn index_error(i: i32, n: i32) -> ! {
    throw("StringIndexOutOfBoundsException", format!("index {i}, length {n}"))
}
/// Byte offset of UTF-16 offset `i`.
fn byte_at(s: &str, i: i32) -> usize {
    if s.is_ascii() {
        return i as usize;
    }
    let mut u = 0;
    for (b, c) in s.char_indices() {
        if u == i {
            return b;
        }
        u += c.len_utf16() as i32;
        if u > i {
            throw("Unsupported", "a string cut inside a surrogate pair");
        }
    }
    s.len()
}
pub trait KtString {
    fn s(&self) -> &str;
    /// `length`: UTF-16 units.
    fn length(&self) -> i32 {
        let s = self.s();
        if s.is_ascii() { s.len() as i32 } else { s.encode_utf16().count() as i32 }
    }
    fn is_not_empty(&self) -> bool {
        !self.s().is_empty()
    }
    fn is_blank(&self) -> bool {
        self.s().chars().all(java::kotlin_is_whitespace)
    }
    fn is_not_blank(&self) -> bool {
        !self.is_blank()
    }
    /// `indexOf(needle)`: a UTF-16 offset, -1 for none.
    fn index_of(&self, needle: &str) -> i32 {
        self.s().find(needle).map_or(-1, |b| self.s()[..b].length())
    }
    fn last_index_of(&self, needle: &str) -> i32 {
        self.s().rfind(needle).map_or(-1, |b| self.s()[..b].length())
    }
    fn contains_ignore_case(&self, needle: &str) -> bool {
        strings::index_of(&units(self.s()), &units(needle), 0, true) >= 0
    }
    fn equals_ignore_case(&self, other: &str) -> bool {
        let (a, b) = (units(self.s()), units(other));
        a.len() == b.len() && strings::region_matches(&a, 0, &b, 0, a.len(), true)
    }
    fn starts_with_ignore_case(&self, prefix: &str) -> bool {
        let (a, b) = (units(self.s()), units(prefix));
        strings::region_matches(&a, 0, &b, 0, b.len(), true)
    }
    fn ends_with_ignore_case(&self, suffix: &str) -> bool {
        let (a, b) = (units(self.s()), units(suffix));
        strings::region_matches(&a, a.len() as i64 - b.len() as i64, &b, 0, b.len(), true)
    }
    fn chars_list(&self) -> Vec<Char> {
        self.s().encode_utf16().map(Char).collect()
    }
    fn char_at(&self, i: i32) -> Char {
        self.char_or_null(i).unwrap_or_else(|| index_error(i, self.length()))
    }
    /// `getOrNull(i)`.
    fn char_or_null(&self, i: i32) -> Option<Char> {
        if i < 0 { None } else { self.s().encode_utf16().nth(i as usize).map(Char) }
    }
    fn first_or_null(&self) -> Option<Char> {
        self.char_or_null(0)
    }
    fn last_or_null(&self) -> Option<Char> {
        self.s().encode_utf16().last().map(Char)
    }
    fn first(&self) -> Char {
        self.s().first_or_null().unwrap_or_else(|| throw("NoSuchElementException", "Char sequence is empty."))
    }
    fn last(&self) -> Char {
        self.s().last_or_null().unwrap_or_else(|| throw("NoSuchElementException", "Char sequence is empty."))
    }
    fn substring_before(&self, delimiter: &str) -> &str {
        self.s().split_once(delimiter).map_or(self.s(), |x| x.0)
    }
    fn substring_after(&self, delimiter: &str) -> &str {
        self.s().split_once(delimiter).map_or(self.s(), |x| x.1)
    }
    fn substring_before_last(&self, delimiter: &str) -> &str {
        self.s().rsplit_once(delimiter).map_or(self.s(), |x| x.0)
    }
    fn substring_after_last(&self, delimiter: &str) -> &str {
        self.s().rsplit_once(delimiter).map_or(self.s(), |x| x.1)
    }
    fn remove_prefix(&self, prefix: &str) -> &str {
        self.s().strip_prefix(prefix).unwrap_or(self.s())
    }
    fn remove_suffix(&self, suffix: &str) -> &str {
        self.s().strip_suffix(suffix).unwrap_or(self.s())
    }
    fn remove_surrounding(&self, d: &str) -> &str {
        let s = self.s();
        if s.len() >= 2 * d.len() && s.starts_with(d) && s.ends_with(d) { &s[d.len()..s.len() - d.len()] } else { s }
    }
    /// `trim()`.
    fn trimmed(&self) -> &str {
        self.s().trim_matches(java::kotlin_is_whitespace)
    }
    fn trimmed_start(&self) -> &str {
        self.s().trim_start_matches(java::kotlin_is_whitespace)
    }
    fn trimmed_end(&self) -> &str {
        self.s().trim_end_matches(java::kotlin_is_whitespace)
    }
    fn lowercase(&self) -> String {
        let k = strings::lower_kstr(&greenlight::rulesrc::value::KStr::new(self.s()));
        k.as_str().unwrap_or_else(|| throw("Unsupported", "a lone surrogate")).to_string()
    }
    fn uppercase(&self) -> String {
        let k = strings::upper_kstr(&greenlight::rulesrc::value::KStr::new(self.s()));
        k.as_str().unwrap_or_else(|| throw("Unsupported", "a lone surrogate")).to_string()
    }
    /// `replaceFirst(old, new)`.
    fn replace_first(&self, old: &str, new: &str) -> String {
        self.s().replacen(old, new, 1)
    }
    /// `take(n)`, `drop(n)`, `dropLast(n)`: UTF-16 units.
    fn take(&self, n: i32) -> &str {
        if n < 0 {
            throw("IllegalArgumentException", format!("Requested character count {n} is less than zero."))
        }
        &self.s()[..byte_at(self.s(), n.min(self.length()))]
    }
    fn drop(&self, n: i32) -> &str {
        if n < 0 {
            throw("IllegalArgumentException", format!("Requested character count {n} is less than zero."))
        }
        &self.s()[byte_at(self.s(), n.min(self.length()))..]
    }
    fn drop_last(&self, n: i32) -> &str {
        if n < 0 {
            throw("IllegalArgumentException", format!("Requested character count {n} is less than zero."))
        }
        self.s().take((self.length() - n).max(0))
    }
    /// `substring(start, end)`.
    fn substring(&self, start: i32, end: i32) -> &str {
        let n = self.length();
        if start < 0 || end > n || start > end {
            index_error(start, n);
        }
        &self.s()[byte_at(self.s(), start)..byte_at(self.s(), end)]
    }
    fn substring_from(&self, start: i32) -> &str {
        self.substring(start, self.length())
    }
    /// `split(delimiter)`: a list.
    fn split_to_list(&self, delimiter: &str) -> Vec<String> {
        if delimiter.is_empty() {
            throw("Unsupported", "split on an empty delimiter");
        }
        self.s().split(delimiter).map(String::from).collect()
    }
    /// `lines()`, `lineSequence()`: `\r\n`, `\n` and `\r` end a line.
    fn lines_list(&self) -> Vec<String> {
        strings::split_lines(&units(self.s())).iter().map(|l| String::from_utf16_lossy(l)).collect()
    }
    fn filter_chars(&self, mut f: impl FnMut(Char) -> bool) -> String {
        String::from_utf16_lossy(&units(self.s()).into_iter().filter(|&u| f(Char(u))).collect::<Vec<u16>>())
    }
    fn if_empty<'a>(&'a self, default: &'a str) -> &'a str {
        if self.s().is_empty() { default } else { self.s() }
    }
    fn substring_after_or<'a>(&'a self, delimiter: &str, missing: &'a str) -> &'a str {
        self.s().split_once(delimiter).map_or(missing, |x| x.1)
    }
    fn filter_not_chars(&self, mut f: impl FnMut(Char) -> bool) -> String {
        self.filter_chars(|c| !f(c))
    }
    fn trim_chars(&self, chars: &[Char]) -> &str {
        self.s().trim_matches(|c: char| chars.contains(&Char::of(c)))
    }
    fn to_int_or_null(&self) -> Option<i32> {
        let s = self.s();
        let d = s.strip_prefix(['-', '+']).unwrap_or(s);
        if d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) {
            if d.chars().any(|c| !c.is_ascii() && java::is_digit(c)) {
                throw("Unsupported", "toIntOrNull of other digits");
            }
            return None;
        }
        s.parse().ok()
    }
    /// `replaceFirstChar { }`.
    fn replace_first_char(&self, f: impl FnOnce(Char) -> String) -> String {
        match self.s().first_or_null() {
            Some(c) => format!("{}{}", f(c), self.s().drop(1)),
            None => String::new(),
        }
    }
    /// `trimIndent()`.
    fn trim_indent(&self) -> String {
        let ls = self.lines_list();
        let last = ls.len() - 1;
        let blank = |c: char| java::kotlin_is_whitespace(c);
        let min = ls.iter().filter(|l| !l.is_blank()).map(|l| l.chars().take_while(|&c| blank(c)).count()).min().unwrap_or(0);
        let mut out: Vec<String> = Vec::new();
        for (i, l) in ls.iter().enumerate() {
            if (i == 0 || i == last) && l.is_blank() {
                continue;
            }
            out.push(l.chars().skip(min).collect());
        }
        out.join("\n")
    }
    /// `trimMargin()`.
    fn trim_margin(&self) -> String {
        let ls = self.lines_list();
        let last = ls.len() - 1;
        let mut out: Vec<String> = Vec::new();
        for (i, l) in ls.iter().enumerate() {
            if (i == 0 || i == last) && l.is_blank() {
                continue;
            }
            out.push(match l.trimmed_start().strip_prefix('|') {
                Some(r) => r.to_string(),
                None => l.clone(),
            });
        }
        out.join("\n")
    }
}
impl KtString for str {
    fn s(&self) -> &str {
        self
    }
}

// --- Regex ---------------------------------------------------------------------------------------

/// `kotlin.text.Regex`, on greenlight's port of `java.util.regex`.
#[derive(Clone)]
pub struct Regex(std::sync::Arc<greenlight::regex::Regex>, std::sync::Arc<str>);
impl PartialEq for Regex {
    fn eq(&self, o: &Regex) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &o.0)
    }
}
#[derive(Clone, Debug)]
pub struct MatchResult {
    value: String,
    range: IntRange,
}
impl MatchResult {
    pub fn value(&self) -> &str {
        &self.value
    }
    pub fn range(&self) -> IntRange {
        self.range
    }
}
impl Regex {
    pub fn new(pattern: &str) -> Regex {
        Regex::with_flags(pattern, 0)
    }
    /// `Regex(pattern, RegexOption.IGNORE_CASE)`: Java's flag bits (Kotlin adds UNICODE_CASE to it).
    pub fn with_flags(pattern: &str, flags: u32) -> Regex {
        Regex(std::sync::Arc::new(greenlight::regex::Regex::with_flags(pattern, flags).unwrap_or_else(|e| throw("PatternSyntaxException", e))), pattern.into())
    }
    /// `toString()`: the pattern as written.
    pub fn pattern(&self) -> &str {
        &self.1
    }
    pub fn contains_match_in(&self, input: &str) -> bool {
        self.0.contains_match(input)
    }
    pub fn matches(&self, input: &str) -> bool {
        self.0.matches(input)
    }
    fn result(input: &str, (s, e): (usize, usize)) -> MatchResult {
        let first = input[..s].length();
        let value = input[s..e].to_string();
        let last = first + value.length() - 1;
        MatchResult { value, range: IntRange { first, last } }
    }
    pub fn find(&self, input: &str) -> Option<MatchResult> {
        self.0.find(input).map(|m| Regex::result(input, m))
    }
    pub fn find_all(&self, input: &str) -> Vec<MatchResult> {
        let (mut out, mut at) = (Vec::new(), 0);
        while at <= input.len() {
            let Some((s, e)) = self.0.find_at(input, at) else { break };
            out.push(Regex::result(input, (s, e)));
            at = if e > s { e } else { e + input[e..].chars().next().map_or(1, char::len_utf8) };
        }
        out
    }
    /// `replace(input, replacement)` of a replacement without `$` or `\`.
    pub fn replace(&self, input: &str, replacement: &str) -> String {
        if replacement.contains(['$', '\\']) {
            throw("Unsupported", "a replacement with group references");
        }
        let (mut out, mut at, mut last) = (String::new(), 0, 0);
        while at <= input.len() {
            let Some((s, e)) = self.0.find_at(input, at) else { break };
            out.push_str(&input[last..s]);
            out.push_str(replacement);
            last = e;
            at = if e > s { e } else { e + input[e..].chars().next().map_or(1, char::len_utf8) };
        }
        out.push_str(&input[last..]);
        out
    }
}

/// `first..last`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntRange {
    pub first: i32,
    pub last: i32,
}
pub fn range(first: i32, last: i32) -> IntRange {
    IntRange { first, last }
}
pub fn until(first: i32, end: i32) -> IntRange {
    if end == i32::MIN { IntRange { first: 1, last: 0 } } else { IntRange { first, last: end - 1 } }
}
impl IntRange {
    pub fn first(self) -> i32 {
        self.first
    }
    pub fn last(self) -> i32 {
        self.last
    }
    pub fn has(self, x: i32) -> bool {
        self.first <= x && x <= self.last
    }
    pub fn is_empty(self) -> bool {
        self.first > self.last
    }
    pub fn to_list(self) -> Vec<i32> {
        (self.first..=self.last).collect()
    }
}
impl IntoIterator for IntRange {
    type Item = i32;
    type IntoIter = std::ops::RangeInclusive<i32>;
    fn into_iter(self) -> Self::IntoIter {
        self.first..=self.last
    }
}

// --- Lists, sets, maps ---------------------------------------------------------------------------

fn no_element(what: &str) -> ! {
    throw("NoSuchElementException", what)
}
/// `kotlin.collections` on slices, `Vec`, `LinkedSet` and `LinkedMap` (as its entries): eager.
pub trait KtList<T: Clone> {
    fn items(&self) -> &[T];
    fn size(&self) -> i32 {
        self.items().len() as i32
    }
    fn is_not_empty(&self) -> bool {
        !self.items().is_empty()
    }
    fn any(&self, mut f: impl FnMut(T) -> bool) -> bool {
        self.items().iter().any(|x| f(x.clone()))
    }
    fn all(&self, mut f: impl FnMut(T) -> bool) -> bool {
        self.items().iter().all(|x| f(x.clone()))
    }
    fn none(&self, f: impl FnMut(T) -> bool) -> bool {
        !self.any(f)
    }
    fn count(&self, mut f: impl FnMut(T) -> bool) -> i32 {
        self.items().iter().filter(|x| f((*x).clone())).count() as i32
    }
    /// `x in list`.
    fn has<Q>(&self, x: Q) -> bool
    where
        T: PartialEq<Q>,
    {
        self.items().iter().any(|y| *y == x)
    }
    fn index_of<Q>(&self, x: Q) -> i32
    where
        T: PartialEq<Q>,
    {
        self.items().iter().position(|y| *y == x).map_or(-1, |i| i as i32)
    }
    fn index_of_first(&self, mut f: impl FnMut(T) -> bool) -> i32 {
        self.items().iter().position(|x| f(x.clone())).map_or(-1, |i| i as i32)
    }
    fn first_or_null(&self) -> Option<T> {
        self.items().first().cloned()
    }
    fn last_or_null(&self) -> Option<T> {
        self.items().last().cloned()
    }
    /// `first()`, `last()`, `single()`.
    fn first_or_throw(&self) -> T {
        self.first_or_null().unwrap_or_else(|| no_element("List is empty."))
    }
    fn last_or_throw(&self) -> T {
        self.last_or_null().unwrap_or_else(|| no_element("List is empty."))
    }
    fn single(&self) -> T {
        match self.items() {
            [x] => x.clone(),
            [] => no_element("List is empty."),
            _ => throw("IllegalArgumentException", "List has more than one element."),
        }
    }
    fn single_or_null(&self) -> Option<T> {
        match self.items() {
            [x] => Some(x.clone()),
            _ => None,
        }
    }
    /// `find { }`, `firstOrNull { }`, `lastOrNull { }`, `singleOrNull { }`, `first { }`.
    fn find(&self, mut f: impl FnMut(T) -> bool) -> Option<T> {
        self.items().iter().find(|x| f((*x).clone())).cloned()
    }
    fn find_last(&self, mut f: impl FnMut(T) -> bool) -> Option<T> {
        self.items().iter().rev().find(|x| f((*x).clone())).cloned()
    }
    fn find_single(&self, f: impl FnMut(T) -> bool) -> Option<T> {
        self.filter(f).single_or_null()
    }
    fn first_where(&self, f: impl FnMut(T) -> bool) -> T {
        self.find(f).unwrap_or_else(|| no_element("Collection contains no element matching the predicate."))
    }
    fn get_or_null(&self, i: i32) -> Option<T> {
        if i < 0 { None } else { self.items().get(i as usize).cloned() }
    }
    /// `list[i]`.
    fn at(&self, i: i32) -> T {
        self.get_or_null(i).unwrap_or_else(|| throw("IndexOutOfBoundsException", format!("Index {i} out of bounds for length {}", self.size())))
    }
    fn filter(&self, mut f: impl FnMut(T) -> bool) -> Vec<T> {
        self.items().iter().filter(|x| f((*x).clone())).cloned().collect()
    }
    fn filter_not(&self, mut f: impl FnMut(T) -> bool) -> Vec<T> {
        self.filter(|x| !f(x))
    }
    fn map<R>(&self, f: impl FnMut(T) -> R) -> Vec<R> {
        self.items().iter().cloned().map(f).collect()
    }
    fn map_not_null<R>(&self, f: impl FnMut(T) -> Option<R>) -> Vec<R> {
        self.items().iter().cloned().filter_map(f).collect()
    }
    fn flat_map<R>(&self, f: impl FnMut(T) -> Vec<R>) -> Vec<R> {
        self.items().iter().cloned().flat_map(f).collect()
    }
    fn first_not_null_of_or_null<R>(&self, f: impl FnMut(T) -> Option<R>) -> Option<R> {
        self.items().iter().cloned().find_map(f)
    }
    fn max_of_or_null(&self, f: impl FnMut(T) -> i32) -> Option<i32> {
        self.items().iter().cloned().map(f).max()
    }
    fn sum_of(&self, f: impl FnMut(T) -> i32) -> i32 {
        self.items().iter().cloned().map(f).fold(0, i32::wrapping_add)
    }
    fn filter_is_instance<'f, R: Psi<'f>>(&self) -> Vec<R>
    where
        T: Psi<'f>,
    {
        self.items().iter().filter_map(|x| x.as_::<R>()).collect()
    }
    fn with_index(&self) -> Vec<(i32, T)> {
        self.items().iter().cloned().enumerate().map(|(i, x)| (i as i32, x)).collect()
    }
    fn take(&self, n: i32) -> Vec<T> {
        self.items().iter().take(count(n)).cloned().collect()
    }
    fn drop(&self, n: i32) -> Vec<T> {
        self.items().iter().skip(count(n)).cloned().collect()
    }
    fn drop_last(&self, n: i32) -> Vec<T> {
        self.items()[..self.items().len().saturating_sub(count(n))].to_vec()
    }
    fn reversed(&self) -> Vec<T> {
        self.items().iter().rev().cloned().collect()
    }
    fn sorted(&self) -> Vec<T>
    where
        T: Ord,
    {
        let mut v = self.items().to_vec();
        v.sort();
        v
    }
    fn plus(&self, other: &[T]) -> Vec<T> {
        [self.items(), other].concat()
    }
    fn plus_element(&self, x: T) -> Vec<T> {
        self.plus(&[x])
    }
    fn distinct(&self) -> Vec<T>
    where
        T: PartialEq,
    {
        self.to_set().0
    }
    fn join_to_string(&self, separator: &str) -> String
    where
        T: fmt::Display,
    {
        self.map(|x| x.to_string()).join(separator)
    }
    fn to_list(&self) -> Vec<T> {
        self.items().to_vec()
    }
    /// `toSet()`: in insertion order.
    fn to_set(&self) -> LinkedSet<T>
    where
        T: PartialEq,
    {
        let mut out = LinkedSet::new();
        for x in self.items() {
            out.add(x.clone());
        }
        out
    }
    /// `associate { }`, `toMap()` of pairs.
    fn associate<K: PartialEq + Clone, V: Clone>(&self, f: impl FnMut(T) -> (K, V)) -> LinkedMap<K, V> {
        map_of(self.map(f))
    }
    fn as_sequence<'a>(&self) -> Sequence<'a, T>
    where
        T: 'a,
    {
        Sequence::of(self.items().to_vec())
    }
}
fn count(n: i32) -> usize {
    usize::try_from(n).unwrap_or_else(|_| throw("IllegalArgumentException", format!("Requested element count {n} is less than zero.")))
}
impl<T: Clone> KtList<T> for [T] {
    fn items(&self) -> &[T] {
        self
    }
}
pub trait KtNullableList<T: Clone> {
    fn filter_not_null(&self) -> Vec<T>;
}
impl<T: Clone> KtNullableList<T> for [Option<T>] {
    fn filter_not_null(&self) -> Vec<T> {
        self.iter().flatten().cloned().collect()
    }
}
pub trait KtNestedList<T: Clone> {
    fn flatten(&self) -> Vec<T>;
}
impl<T: Clone> KtNestedList<T> for [Vec<T>] {
    fn flatten(&self) -> Vec<T> {
        self.concat()
    }
}
/// A list of borrowed strings as owned ones.
pub trait KtStrings {
    fn strings(&self) -> Vec<String>;
}
impl<S: AsRef<str>> KtStrings for [S] {
    fn strings(&self) -> Vec<String> {
        self.iter().map(|s| s.as_ref().to_string()).collect()
    }
}
pub trait KtMutableList<T> {
    fn add(&mut self, x: T) -> bool;
    fn add_all(&mut self, xs: Vec<T>) -> bool;
    fn remove_at(&mut self, index: i32) -> T;
    fn remove_last(&mut self) -> T;
    fn remove_last_or_null(&mut self) -> Option<T>;
    fn set_at(&mut self, index: i32, x: T);
}
impl<T> KtMutableList<T> for Vec<T> {
    fn add(&mut self, x: T) -> bool {
        self.push(x);
        true
    }
    fn add_all(&mut self, xs: Vec<T>) -> bool {
        let any = !xs.is_empty();
        self.extend(xs);
        any
    }
    fn remove_at(&mut self, index: i32) -> T {
        if index < 0 || index as usize >= self.len() {
            throw("IndexOutOfBoundsException", format!("Index {index} out of bounds for length {}", self.len()));
        }
        self.remove(index as usize)
    }
    fn remove_last(&mut self) -> T {
        self.pop().unwrap_or_else(|| no_element("List is empty."))
    }
    fn remove_last_or_null(&mut self) -> Option<T> {
        self.pop()
    }
    fn set_at(&mut self, index: i32, x: T) {
        if index < 0 || index as usize >= self.len() {
            throw("IndexOutOfBoundsException", format!("Index {index} out of bounds for length {}", self.len()));
        }
        self[index as usize] = x;
    }
}

/// A `Set` that keeps insertion order. (Linear: a rule's sets are small.)
#[derive(Clone, Debug)]
pub struct LinkedSet<T>(Vec<T>);
impl<T> Default for LinkedSet<T> {
    fn default() -> Self {
        LinkedSet(Vec::new())
    }
}
impl<T> Deref for LinkedSet<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.0
    }
}
impl<T> IntoIterator for LinkedSet<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
pub fn set_of<T: PartialEq + Clone>(items: impl IntoIterator<Item = T>) -> LinkedSet<T> {
    let mut s = LinkedSet::new();
    for x in items {
        s.add(x);
    }
    s
}
impl<T> LinkedSet<T> {
    pub fn new() -> Self {
        LinkedSet(Vec::new())
    }
    pub fn clear(&mut self) {
        self.0.clear()
    }
}
impl<T: PartialEq + Clone> LinkedSet<T> {
    pub fn add(&mut self, x: T) -> bool {
        let new = !self.0.contains(&x);
        if new {
            self.0.push(x);
        }
        new
    }
    pub fn add_all(&mut self, xs: Vec<T>) -> bool {
        let n = self.0.len();
        for x in xs {
            self.add(x);
        }
        self.0.len() > n
    }
    pub fn remove(&mut self, x: T) -> bool {
        let n = self.0.len();
        self.0.retain(|y| *y != x);
        self.0.len() < n
    }
    /// `set + other`.
    pub fn union(&self, other: &[T]) -> LinkedSet<T> {
        let mut out = self.clone();
        for x in other {
            out.add(x.clone());
        }
        out
    }
    pub fn strings(&self) -> LinkedSet<String>
    where
        T: AsRef<str>,
    {
        LinkedSet(self.0.iter().map(|s| s.as_ref().to_string()).collect())
    }
}

/// A `Map` that keeps insertion order; as a list, its entries.
#[derive(Clone, Debug)]
pub struct LinkedMap<K, V>(Vec<(K, V)>);
impl<K, V> Default for LinkedMap<K, V> {
    fn default() -> Self {
        LinkedMap(Vec::new())
    }
}
impl<K, V> Deref for LinkedMap<K, V> {
    type Target = [(K, V)];
    fn deref(&self) -> &[(K, V)] {
        &self.0
    }
}
impl<K, V> IntoIterator for LinkedMap<K, V> {
    type Item = (K, V);
    type IntoIter = std::vec::IntoIter<(K, V)>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
pub fn map_of<K: PartialEq + Clone, V: Clone>(items: impl IntoIterator<Item = (K, V)>) -> LinkedMap<K, V> {
    let mut m = LinkedMap(Vec::new());
    for (k, v) in items {
        m.put(k, v);
    }
    m
}
impl<K, V: Clone> LinkedMap<K, V> {
    pub fn clear(&mut self) {
        self.0.clear()
    }
    /// `map[key]`.
    pub fn value_of<Q>(&self, key: Q) -> Option<V>
    where
        K: PartialEq<Q>,
    {
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())
    }
    pub fn get_value<Q>(&self, key: Q) -> V
    where
        K: PartialEq<Q>,
    {
        self.value_of(key).unwrap_or_else(|| no_element("Key is missing in the map."))
    }
    pub fn contains_key<Q>(&self, key: Q) -> bool
    where
        K: PartialEq<Q>,
    {
        self.0.iter().any(|(k, _)| *k == key)
    }
    pub fn values(&self) -> Vec<V> {
        self.0.iter().map(|(_, v)| v.clone()).collect()
    }
}
impl<K: PartialEq + Clone, V: Clone> LinkedMap<K, V> {
    pub fn put(&mut self, key: K, value: V) -> Option<V> {
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => Some(std::mem::replace(v, value)),
            None => {
                self.0.push((key, value));
                None
            }
        }
    }
    pub fn keys(&self) -> LinkedSet<K> {
        LinkedSet(self.0.iter().map(|(k, _)| k.clone()).collect())
    }
}

// --- Sequence ------------------------------------------------------------------------------------

/// A `Sequence`: nothing runs before a terminal function asks for it.
pub struct Sequence<'a, T>(Box<dyn Iterator<Item = T> + 'a>);
/// `generateSequence(seed) { next }`.
pub fn generate_sequence<'a, T: Clone + 'a>(seed: Option<T>, mut next: impl FnMut(T) -> Option<T> + 'a) -> Sequence<'a, T> {
    Sequence(Box::new(std::iter::successors(seed, move |x| next(x.clone()))))
}
impl<'a, T> IntoIterator for Sequence<'a, T> {
    type Item = T;
    type IntoIter = Box<dyn Iterator<Item = T> + 'a>;
    fn into_iter(self) -> Self::IntoIter {
        self.0
    }
}
impl<'a, T: Clone + 'a> Sequence<'a, T> {
    pub fn of(items: Vec<T>) -> Self {
        Sequence(Box::new(items.into_iter()))
    }
    pub fn map<R: 'a>(self, f: impl FnMut(T) -> R + 'a) -> Sequence<'a, R> {
        Sequence(Box::new(self.0.map(f)))
    }
    pub fn map_not_null<R: 'a>(self, f: impl FnMut(T) -> Option<R> + 'a) -> Sequence<'a, R> {
        Sequence(Box::new(self.0.filter_map(f)))
    }
    pub fn filter(self, mut f: impl FnMut(T) -> bool + 'a) -> Self {
        Sequence(Box::new(self.0.filter(move |x| f(x.clone()))))
    }
    pub fn filter_not(self, mut f: impl FnMut(T) -> bool + 'a) -> Self {
        self.filter(move |x| !f(x))
    }
    pub fn take_while(self, mut f: impl FnMut(T) -> bool + 'a) -> Self {
        Sequence(Box::new(self.0.take_while(move |x| f(x.clone()))))
    }
    pub fn drop(self, n: i32) -> Self {
        Sequence(Box::new(self.0.skip(count(n))))
    }
    pub fn take(self, n: i32) -> Self {
        Sequence(Box::new(self.0.take(count(n))))
    }
    pub fn filter_is_instance<'f: 'a, R: Psi<'f>>(self) -> Sequence<'a, R>
    where
        T: Psi<'f>,
    {
        Sequence(Box::new(self.0.filter_map(|x| x.as_::<R>())))
    }
    pub fn any(mut self, f: impl FnMut(T) -> bool) -> bool {
        self.0.any(f)
    }
    pub fn all(mut self, f: impl FnMut(T) -> bool) -> bool {
        self.0.all(f)
    }
    pub fn none(self, f: impl FnMut(T) -> bool) -> bool {
        !self.any(f)
    }
    pub fn count(self, mut f: impl FnMut(T) -> bool) -> i32 {
        self.0.filter(|x| f(x.clone())).count() as i32
    }
    pub fn size(self) -> i32 {
        self.0.count() as i32
    }
    pub fn has<Q>(mut self, x: Q) -> bool
    where
        T: PartialEq<Q>,
    {
        self.0.any(|y| y == x)
    }
    pub fn find(mut self, mut f: impl FnMut(T) -> bool) -> Option<T> {
        self.0.find(|x| f(x.clone()))
    }
    pub fn first_or_null(mut self) -> Option<T> {
        self.0.next()
    }
    pub fn first_or_throw(mut self) -> T {
        self.0.next().unwrap_or_else(|| no_element("Sequence is empty."))
    }
    pub fn last_or_null(self) -> Option<T> {
        self.0.last()
    }
    pub fn max_of_or_null(self, f: impl FnMut(T) -> i32) -> Option<i32> {
        self.0.map(f).max()
    }
    pub fn first_not_null_of_or_null<R>(mut self, f: impl FnMut(T) -> Option<R>) -> Option<R> {
        self.0.find_map(f)
    }
    pub fn to_list(self) -> Vec<T> {
        self.0.collect()
    }
    pub fn to_set(self) -> LinkedSet<T>
    where
        T: PartialEq,
    {
        set_of(self.0)
    }
    pub fn associate<K: PartialEq + Clone, V: Clone>(self, f: impl FnMut(T) -> (K, V)) -> LinkedMap<K, V> {
        map_of(self.0.map(f))
    }
    pub fn join_to_string(self, separator: &str) -> String
    where
        T: fmt::Display,
    {
        self.0.map(|x| x.to_string()).collect::<Vec<_>>().join(separator)
    }
}

// --- PSI -----------------------------------------------------------------------------------------

/// `root.modifiedText`: greenlight changes no file, so writing it stops the rule.
pub trait KtFileText<'f>: Copy {
    fn modified_text(self) -> Option<&'f str> {
        None
    }
    fn set_modified_text(self, _text: &str) {
        throw("Unsupported", "a rule that changes the file")
    }
}
impl<'f> KtFileText<'f> for KtFile<'f> {}
pub trait KtDeclarationName<'f> {
    fn declared_name(self) -> Option<&'f str>;
}
impl<'f> KtDeclarationName<'f> for KtDeclaration<'f> {
    fn declared_name(self) -> Option<&'f str> {
        self.as_::<KtNamedDeclaration>().and_then(|it| it.name())
    }
}
pub trait KtFileAnnotations<'f> {
    fn annotation_entries(self) -> Vec<KtAnnotationEntry<'f>>;
}
impl<'f> KtFileAnnotations<'f> for KtFileAnnotationList<'f> {
    fn annotation_entries(self) -> Vec<KtAnnotationEntry<'f>> {
        // `@file:[A B]` is one KtAnnotation that holds the entries.
        let mut entries = Vec::new();
        for child in PsiElement::from(self).children() {
            if let Some(it) = child.as_::<KtAnnotationEntry>() {
                entries.push(it);
            } else if let Some(it) = child.as_::<KtAnnotation>() {
                entries.extend(it.get_children_of_type::<KtAnnotationEntry>());
            }
        }
        entries
    }
}
pub trait KtNullableTypeArguments<'f> {
    fn type_arguments_as_types(self) -> Vec<KtTypeReference<'f>>;
}
impl<'f> KtNullableTypeArguments<'f> for KtNullableType<'f> {
    fn type_arguments_as_types(self) -> Vec<KtTypeReference<'f>> {
        // As in the PSI: the inner type answers. An unknown kind of type stops the rule.
        let Some(inner) = self.inner_type() else { return Vec::new() };
        if let Some(it) = inner.as_::<KtUserType>() {
            return it.type_arguments_as_types();
        }
        if let Some(it) = inner.as_::<KtNullableType>() {
            return it.type_arguments_as_types();
        }
        if !inner.is::<KtFunctionType>() {
            throw("Unsupported", "the type arguments of this type");
        }
        let mut types = Vec::new();
        for child in PsiElement::from(inner).children() {
            if let Some(it) = child.as_::<KtTypeReference>() {
                types.push(it);
            } else if let Some(it) = child.as_::<KtParameterList>() {
                types.extend(it.parameters().into_iter().map(|it| it.type_reference().unwrap_or_else(|| throw("Unsupported", "a null type argument"))));
            } else {
                throw("Unsupported", "a receiver of a function type");
            }
        }
        types
    }
}

/// `f(value)`, for an option's transform.
pub fn apply<T, U>(value: T, f: impl FnOnce(T) -> U) -> U {
    f(value)
}
