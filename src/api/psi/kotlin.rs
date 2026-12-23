//! Kotlin's strings, collections and nulls on Rust's: the same names, the same results (UTF-16 offsets, eager
//! pipelines, exceptions that stop the rule).
use crate::java;
use crate::rulesrc::spec::{Stop, StopKind};
use crate::rulesrc::stdlib::strings;
use std::fmt;

/// `throw E(message)`: ends the rule (greenlight then reports none of its findings, as detekt's run fails).
pub fn throw(exception: &'static str, message: impl Into<String>) -> ! {
    // `resume_unwind` prints nothing; `Converted::file` catches it.
    let kind = if exception == "Unsupported" { StopKind::Unsupported } else { StopKind::Exception(exception) };
    std::panic::resume_unwind(Box::new(Stop::new(kind, message)))
}

// --- null ----------------------------------------------------------------------------------------

pub trait KotlinNull<T> {
    /// `x!!`, `first()`, `last()`: the value, or the exception.
    fn or_throw(self) -> T;
}
impl<T> KotlinNull<T> for Option<T> {
    fn or_throw(self) -> T {
        self.unwrap_or_else(|| throw("NullPointerException", "null"))
    }
}
pub trait KotlinNullString<'a> {
    /// `orEmpty()`.
    fn or_empty(self) -> &'a str;
}
impl<'a> KotlinNullString<'a> for Option<&'a str> {
    fn or_empty(self) -> &'a str {
        self.unwrap_or("")
    }
}
/// `"$x"` of a nullable value: `null` when there is none.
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

// --- Char ----------------------------------------------------------------------------------------

/// A Kotlin `Char`: a UTF-16 unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Char(pub u16);
impl Char {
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
    pub fn is_whitespace(self) -> bool {
        self.test(java::kotlin_is_whitespace)
    }
}

// --- String --------------------------------------------------------------------------------------

/// `kotlin.text` on `str`. `starts_with`, `ends_with`, `contains`, `==` and `is_empty` are Rust's own (the same results);
/// `len`, `find` and `trim` are not: `length`, `index_of` and `trimmed`.
pub trait KotlinString {
    fn s(&self) -> &str;
    /// `length`: UTF-16 units.
    fn length(&self) -> i32 {
        let s = self.s();
        if s.is_ascii() { s.len() as i32 } else { s.encode_utf16().count() as i32 }
    }
    /// `indexOf(needle)`: a UTF-16 offset, `-1` for none.
    fn index_of(&self, needle: &str) -> i32 {
        self.s().find(needle).map_or(-1, |b| self.s()[..b].length())
    }
    /// `contains(needle, ignoreCase = true)`.
    fn contains_ignore_case(&self, needle: &str) -> bool {
        let u = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        strings::index_of(&u(self.s()), &u(needle), 0, true) >= 0
    }
    fn first_or_null(&self) -> Option<Char> {
        self.s().encode_utf16().next().map(Char)
    }
    /// `first()`.
    fn first(&self) -> Char {
        self.s().first_or_null().unwrap_or_else(|| throw("NoSuchElementException", "Char sequence is empty."))
    }
    fn substring_before(&self, delimiter: &str) -> &str {
        self.s().split_once(delimiter).map_or(self.s(), |x| x.0)
    }
    fn substring_after_last(&self, delimiter: &str) -> &str {
        self.s().rsplit_once(delimiter).map_or(self.s(), |x| x.1)
    }
    fn remove_suffix(&self, suffix: &str) -> &str {
        self.s().strip_suffix(suffix).unwrap_or(self.s())
    }
    /// `trim()`.
    fn trimmed(&self) -> &str {
        self.s().trim_matches(java::kotlin_is_whitespace)
    }
}
impl KotlinString for str {
    fn s(&self) -> &str {
        self
    }
}

// --- Collections ---------------------------------------------------------------------------------

/// `kotlin.collections` on slices and `Vec`: eager, as Kotlin's `List` functions.
pub trait KotlinList<T> {
    fn items(&self) -> &[T];
    /// `size`.
    fn size(&self) -> i32 {
        self.items().len() as i32
    }
    fn any(&self, f: impl FnMut(&T) -> bool) -> bool {
        self.items().iter().any(f)
    }
    fn all(&self, f: impl FnMut(&T) -> bool) -> bool {
        self.items().iter().all(f)
    }
    fn none(&self, f: impl FnMut(&T) -> bool) -> bool {
        !self.items().iter().any(f)
    }
    fn count(&self, mut f: impl FnMut(&T) -> bool) -> i32 {
        self.items().iter().filter(|x| f(x)).count() as i32
    }
    /// `x in list`.
    fn has<Q: ?Sized>(&self, x: &Q) -> bool
    where
        T: PartialEq<Q>,
    {
        self.items().iter().any(|y| y == x)
    }
    /// `firstOrNull { }`, `find { }`.
    fn first_or_null(&self, mut f: impl FnMut(&T) -> bool) -> Option<&T> {
        self.items().iter().find(|x| f(x))
    }
    fn filter(&self, mut f: impl FnMut(&T) -> bool) -> Vec<T>
    where
        T: Clone,
    {
        self.items().iter().filter(|x| f(x)).cloned().collect()
    }
    fn map<R>(&self, f: impl FnMut(&T) -> R) -> Vec<R> {
        self.items().iter().map(f).collect()
    }
    fn map_not_null<R>(&self, f: impl FnMut(&T) -> Option<R>) -> Vec<R> {
        self.items().iter().filter_map(f).collect()
    }
    fn flat_map<R>(&self, f: impl FnMut(&T) -> Vec<R>) -> Vec<R> {
        self.items().iter().flat_map(f).collect()
    }
    fn filter_is_instance<'f, R: super::runtime::Psi<'f>>(&self) -> Vec<R>
    where
        T: super::runtime::Psi<'f>,
    {
        self.items().iter().filter_map(|x| x.as_::<R>()).collect()
    }
    /// `joinToString(separator)`.
    fn join_to_string(&self, separator: &str) -> String
    where
        T: fmt::Display,
    {
        self.map(|x| x.to_string()).join(separator)
    }
    /// `toSet()`: in insertion order, as Kotlin's.
    fn to_set(&self) -> LinkedSet<T>
    where
        T: Clone + PartialEq,
    {
        let mut out = LinkedSet(Vec::new());
        for x in self.items() {
            out.add(x.clone());
        }
        out
    }
}
impl<T> KotlinList<T> for [T] {
    fn items(&self) -> &[T] {
        self
    }
}

pub trait KotlinMutableList<T> {
    /// `removeAt(index)`.
    fn remove_at(&mut self, index: i32) -> T;
}
impl<T> KotlinMutableList<T> for Vec<T> {
    fn remove_at(&mut self, index: i32) -> T {
        if index < 0 || index as usize >= self.len() {
            throw("IndexOutOfBoundsException", format!("Index {index} out of bounds for length {}", self.len()));
        }
        self.remove(index as usize)
    }
}

/// A `Set` that keeps insertion order. (Linear: a rule's sets are small. The full facade hashes.)
#[derive(Clone, Debug)]
pub struct LinkedSet<T>(Vec<T>);
/// `setOf(a, b)`, `mutableSetOf(a, b)`.
pub fn set_of<T: PartialEq + Clone, const N: usize>(items: [T; N]) -> LinkedSet<T> {
    items.as_slice().to_set()
}
impl<'a> LinkedSet<&'a str> {
    /// `x in set`.
    pub fn has(&self, x: &str) -> bool {
        self.0.iter().any(|y| *y == x)
    }
}
impl<T: PartialEq> LinkedSet<T> {
    /// `set + other`.
    pub fn plus(&self, other: LinkedSet<T>) -> LinkedSet<T>
    where
        T: Clone,
    {
        let mut out = self.clone();
        for x in other.0 {
            out.add(x);
        }
        out
    }
    pub fn add(&mut self, x: T) -> bool {
        let new = !self.0.contains(&x);
        if new {
            self.0.push(x);
        }
        new
    }
    pub fn contains(&self, x: &T) -> bool {
        self.0.contains(x)
    }
}

/// `generateSequence(seed) { next }`: lazy, as Kotlin's.
pub fn generate_sequence<T: Clone>(seed: Option<T>, mut next: impl FnMut(&T) -> Option<T>) -> impl Iterator<Item = T> {
    std::iter::successors(seed, move |x| next(x))
}
