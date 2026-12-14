//! Path globs, as detekt's `excludes` and lint's `<ignore path>` write them: `*` within a path
//! segment, `**` across segments, `?` one character, `{a,b}` alternatives. Matching is a small
//! backtracking loop over bytes with no allocation.

pub fn glob_match(pattern: &[u8], path: &[u8]) -> bool {
    if pattern.contains(&b'{') {
        // Expand the first `{a,b}` group and try each alternative.
        if let Some(open) = pattern.iter().position(|&b| b == b'{') {
            if let Some(close_rel) = pattern[open..].iter().position(|&b| b == b'}') {
                let close = open + close_rel;
                let (head, tail) = (&pattern[..open], &pattern[close + 1..]);
                for alt in pattern[open + 1..close].split(|&b| b == b',') {
                    let mut p = Vec::with_capacity(head.len() + alt.len() + tail.len());
                    p.extend_from_slice(head);
                    p.extend_from_slice(alt);
                    p.extend_from_slice(tail);
                    if glob_match(&p, path) {
                        return true;
                    }
                }
                return false;
            }
        }
    }
    matches(pattern, path)
}

/// Whether a path names a glob (it has a `*`, `?` or `{`) rather than one file.
pub fn is_glob(s: &str) -> bool {
    s.contains(['*', '?', '{'])
}

/// The files a glob matches, sorted. It is read as written, relative to the current directory
/// unless absolute; the walk starts at the directory before its first wildcard.
pub fn expand(pattern: &str) -> Vec<std::path::PathBuf> {
    let b = pattern.as_bytes();
    let first = b.iter().position(|c| matches!(c, b'*' | b'?' | b'{')).unwrap_or(b.len());
    let base = &pattern[..b[..first].iter().rposition(|&c| c == b'/').map_or(0, |p| p + 1)];
    let depth = if pattern.contains("**") { usize::MAX } else { pattern[base.len()..].matches('/').count() + 1 };
    let mut out = Vec::new();
    let start = if base.is_empty() { "." } else { base };
    walk(std::path::Path::new(start), base, depth, pattern, &mut out);
    out.sort();
    out
}

fn walk(dir: &std::path::Path, prefix: &str, depth: usize, pattern: &str, out: &mut Vec<std::path::PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let rel = format!("{prefix}{name}");
        let Ok(ty) = e.file_type() else { continue };
        if ty.is_dir() {
            if depth > 1 {
                walk(&e.path(), &format!("{rel}/"), depth - 1, pattern, out);
            }
        } else if glob_match(pattern.as_bytes(), rel.as_bytes()) {
            out.push(std::path::PathBuf::from(rel));
        }
    }
}

fn matches(p: &[u8], s: &[u8]) -> bool {
    let (mut pi, mut si) = (0usize, 0usize);
    // Where to resume after the last `*` or `**`: (pattern index after it, string index, crosses `/`).
    let mut star: Option<(usize, usize, bool)> = None;
    let mut dstar: Option<(usize, usize)> = None;
    loop {
        if pi < p.len() {
            let c = p[pi];
            if c == b'*' {
                if pi + 1 < p.len() && p[pi + 1] == b'*' {
                    // `**/` also matches nothing at all: `**/test/**` matches `test/a`.
                    let mut next = pi + 2;
                    if next < p.len() && p[next] == b'/' {
                        next += 1;
                    }
                    dstar = Some((next, si));
                    star = None;
                    pi = next;
                    continue;
                }
                star = Some((pi + 1, si, false));
                pi += 1;
                continue;
            }
            if si < s.len() && (c == s[si] || (c == b'?' && s[si] != b'/')) {
                pi += 1;
                si += 1;
                continue;
            }
        } else if si == s.len() {
            return true;
        }
        // Mismatch: let the nearest `*` take one more byte, or failing that the nearest `**`.
        if let Some((sp, ss, _)) = star {
            if ss < s.len() && s[ss] != b'/' {
                star = Some((sp, ss + 1, false));
                pi = sp;
                si = ss + 1;
                continue;
            }
            star = None;
        }
        if let Some((dp, ds)) = dstar {
            if ds < s.len() {
                // Advance to just past the next `/`, or by one byte inside the last segment.
                let mut ns = ds + 1;
                while ns < s.len() && s[ns - 1] != b'/' {
                    ns += 1;
                }
                dstar = Some((dp, ns));
                pi = dp;
                si = ns;
                continue;
            }
        }
        return false;
    }
}

/// A list of globs, asked whether any matches a path, without trying the globs that cannot:
/// each is filed under the directory its literal start names (`app/src/` for
/// `app/src/**/gen/**`), and a path is tried only against the globs filed under one of its own
/// directories (and those with no literal directory, such as `**/build/**`). With a glob per
/// module, as a 270-module build's detekt excludes are, a file meets its own module's few rather
/// than all of them. The answer is `globs.iter().any(|g| glob_match(g, path))`'s.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GlobSet {
    globs: Vec<String>,
    /// Globs with no literal directory prefix (filed under `""`).
    root_globs: Vec<u32>,
    /// The non-empty literal directory (up to and including its last `/`, before any `*`, `?` or `{`) →
    /// the globs that start with it.
    by_dir: crate::sem::fx::FxMap<Box<[u8]>, Vec<u32>>,
    /// Bitmask of `(dir.len() - 1).min(63)` for every key in `by_dir` so `any()` skips hash
    /// lookups at `/` positions that cannot match any stored directory length.
    dir_lens: u64,
    /// The longest directory in `by_dir`: a path's longer prefixes are not looked up.
    max_dir: usize,
}

impl GlobSet {
    pub fn new(globs: &[String]) -> GlobSet {
        let mut root_globs = Vec::new();
        let mut by_dir: crate::sem::fx::FxMap<Box<[u8]>, Vec<u32>> = crate::sem::fx::FxMap::default();
        let mut dir_lens = 0u64;
        let mut max_dir = 0usize;
        for (i, g) in globs.iter().enumerate() {
            let b = g.as_bytes();
            // Before its first wildcard a glob matches byte for byte, so a path it matches starts
            // with that literal part, and with its directory.
            let literal = &b[..b.iter().position(|c| matches!(c, b'*' | b'?' | b'{')).unwrap_or(b.len())];
            let dir = &literal[..literal.iter().rposition(|&c| c == b'/').map_or(0, |p| p + 1)];
            if dir.is_empty() {
                root_globs.push(i as u32);
            } else {
                dir_lens |= 1u64 << (dir.len() - 1).min(63);
                if dir.len() > max_dir {
                    max_dir = dir.len();
                }
                if let Some(v) = by_dir.get_mut(dir) {
                    v.push(i as u32);
                } else {
                    by_dir.insert(dir.into(), vec![i as u32]);
                }
            }
        }
        GlobSet { globs: globs.to_vec(), root_globs, by_dir, dir_lens, max_dir }
    }

    pub fn is_empty(&self) -> bool {
        self.globs.is_empty()
    }

    /// The directory a glob is filed under (see `GlobSet`).
    #[cfg(test)]
    fn dir_of(glob: &str) -> Vec<u8> {
        let set = GlobSet::new(&[glob.to_string()]);
        if !set.root_globs.is_empty() {
            Vec::new()
        } else {
            set.by_dir.into_keys().next().unwrap().into_vec()
        }
    }

    pub fn any(&self, path: &[u8]) -> bool {
        if self.globs.is_empty() {
            return false;
        }
        if !self.root_globs.is_empty() && self.root_globs.iter().any(|&i| glob_match(self.globs[i as usize].as_bytes(), path)) {
            return true;
        }
        if self.by_dir.is_empty() {
            return false;
        }
        let lim = path.len().min(self.max_dir);
        for (i, &c) in path[..lim].iter().enumerate() {
            if c == b'/' && (self.dir_lens & (1u64 << i.min(63))) != 0 {
                if let Some(ids) = self.by_dir.get(&path[..=i]) {
                    if ids.iter().any(|&id| glob_match(self.globs[id as usize].as_bytes(), path)) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::glob_match as g;

    #[test]
    fn a_glob_set_answers_as_trying_every_glob_would() {
        let globs: Vec<String> = [
            "app/src/main/org/rustls/platformverifier/**",
            "app/build/",
            "features/x/impl/src/**/gen/**",
            "features/*/api/**",
            "**/build/**",
            "lib/{a,b}/**",
            "lib/c?/x.kt",
            "settings.gradle.kts",
            "core/A.kt",
            "*.kts",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let set = super::GlobSet::new(&globs);
        let paths = [
            "app/src/main/org/rustls/platformverifier/A.kt",
            "app/src/main/org/rustls/B.kt",
            "app/build/",
            "app/build/x.kt",
            "features/x/impl/src/main/gen/A.kt",
            "features/x/impl/src/main/A.kt",
            "features/y/api/src/A.kt",
            "features/y/impl/src/A.kt",
            "lib/a/x.kt",
            "lib/b/y/z.kt",
            "lib/c/x.kt",
            "lib/cd/x.kt",
            "lib/c/d/x.kt",
            "settings.gradle.kts",
            "app/settings.gradle.kts",
            "core/A.kt",
            "core/AB.kt",
            "build.gradle.kts",
            "x/build.gradle.kts",
            "",
        ];
        for p in paths {
            let want = globs.iter().any(|gl| g(gl.as_bytes(), p.as_bytes()));
            assert_eq!(set.any(p.as_bytes()), want, "{p}");
        }
        assert!(set.any(b"app/build/x/y.kt") && !set.any(b"app/src/main/B.kt"));
        assert!(!super::GlobSet::new(&[]).any(b"a"));
    }

    #[test]
    fn a_glob_is_filed_under_its_literal_directory() {
        let dir = |g: &str| String::from_utf8(super::GlobSet::dir_of(g)).unwrap();
        // Absolute and relative, a plain file, a trailing slash.
        assert_eq!(dir("app/src/main/**"), "app/src/main/");
        assert_eq!(dir("/abs/dir/**"), "/abs/dir/");
        assert_eq!(dir("/a.kt"), "/");
        assert_eq!(dir("settings.gradle.kts"), "");
        assert_eq!(dir("app/build/"), "app/build/");
        assert_eq!(dir("app/Foo.kt"), "app/");
        // Starting with a wildcard: no literal directory.
        assert_eq!(dir("**/build/**"), "");
        assert_eq!(dir("*/src/**"), "");
        assert_eq!(dir("*.kts"), "");
        assert_eq!(dir("?/a/b"), "");
        // A wildcard ends the literal part, and the directory is what precedes its segment.
        assert_eq!(dir("a/b*/c"), "a/");
        assert_eq!(dir("a/b/c?d/e"), "a/b/");
        assert_eq!(dir("a/b/*.kt"), "a/b/");
        assert_eq!(dir("a/b/**/c"), "a/b/");
        // Braces end the literal part. `[` does not: `matches` has no character classes.
        assert_eq!(dir("a/{b,c}/d"), "a/");
        assert_eq!(dir("{a,b}/c"), "");
        assert_eq!(dir("a/b/{x,y}.kt"), "a/b/");
        assert_eq!(dir("a/b[c]/d"), "a/b[c]/");
        assert_eq!(dir("a/[xy]/z"), "a/[xy]/");
        // A brace inside a literal segment still ends the literal part there.
        assert_eq!(dir("a/b{c,d}/e"), "a/");
    }

    #[test]
    fn a_character_class_is_literal_to_the_matcher_so_the_set_agrees() {
        // `[` is no wildcard here: the matcher compares it byte for byte, as the index does.
        let globs = vec!["a/b[c]/d".to_string(), "a/[xy]/z".to_string()];
        let set = super::GlobSet::new(&globs);
        for p in ["a/b[c]/d", "a/bc/d", "a/[xy]/z", "a/x/z", "a/y/z"] {
            let want = globs.iter().any(|gl| g(gl.as_bytes(), p.as_bytes()));
            assert_eq!(set.any(p.as_bytes()), want, "{p}");
        }
    }

    #[test]
    fn a_glob_set_agrees_with_trying_every_glob_over_a_tree() {
        let dirs = ["", "a/", "a/b/", "a/b/c/", "a/bc/", "ab/", "x/y/", "x/y/gen/", "/", "/a/"];
        let files = ["F.kt", "build/", "build/G.kt", "gen/H.kt", "Foo.kts", "b/c.kt", "c1/d.kt", "{x}/y"];
        let globs: Vec<String> = [
            "a/b/**",
            "a/b/",
            "a/**/c/**",
            "a/b?/F.kt",
            "a/{b,bc}/**",
            "{a,x}/y/**",
            "**/gen/**",
            "**/build/**",
            "*/b/c.kt",
            "*.kts",
            "x/y/gen/*",
            "x/**",
            "/a/**",
            "/",
            "ab/F.kt",
            "a/b/c/",
            "a/b[c]/d",
            "a/b/c?/d.kt",
            "",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let set = super::GlobSet::new(&globs);
        for d in dirs {
            for f in files {
                let p = format!("{d}{f}");
                let want = globs.iter().any(|gl| g(gl.as_bytes(), p.as_bytes()));
                assert_eq!(set.any(p.as_bytes()), want, "{p}");
            }
        }
        // Every glob alone, too: the index must not lose or invent a match for any of them.
        for gl in &globs {
            let one = super::GlobSet::new(std::slice::from_ref(gl));
            for d in dirs {
                for f in files {
                    let p = format!("{d}{f}");
                    assert_eq!(one.any(p.as_bytes()), g(gl.as_bytes(), p.as_bytes()), "{gl} vs {p}");
                }
            }
        }
    }

    #[test]
    fn a_path_longer_or_shorter_than_the_directories_is_tried_right() {
        let set = super::GlobSet::new(&["a/b/c/**".to_string(), "x/*.kt".to_string()]);
        assert!(set.any(b"a/b/c/d/e/f.kt") && set.any(b"x/f.kt") && set.any(b"a/b/c/"));
        assert!(!set.any(b"a/b/c") && !set.any(b"a/b") && !set.any(b"") && !set.any(b"x/y/f.kt"));
        // Many globs under one directory, and one under a directory the path only partly shares.
        let many: Vec<String> = (0..50).map(|i| format!("m/{i}/**")).chain(["m/".to_string() + "a.kt"]).collect();
        let set = super::GlobSet::new(&many);
        assert!(set.any(b"m/49/x/y.kt") && set.any(b"m/a.kt") && !set.any(b"m/50/x.kt") && !set.any(b"n/49/x.kt"));
    }

    #[test]
    fn globs() {
        assert!(g(b"**/test/**", b"app/src/test/kotlin/A.kt"));
        assert!(g(b"**/test/**", b"test/A.kt"));
        assert!(!g(b"**/test/**", b"app/src/testing/A.kt"));
        assert!(g(b"*/src/**/*.kt", b"app/src/main/kotlin/a/B.kt"));
        assert!(!g(b"*/src/**/*.kt", b"features/x/src/main/B.kt"));
        assert!(g(b"features/*/src/**/*.kt", b"features/x/src/main/B.kt"));
        assert!(g(b"**/*.kts", b"build.gradle.kts"));
        assert!(g(b"**/*Test.kt", b"a/b/FooTest.kt"));
        assert!(g(b"**/{test,androidTest}/**", b"a/androidTest/B.kt"));
        assert!(g(b"**", b"anything/at/all"));
        assert!(g(b"**/build/**", b"a/build/x/y.kt"));
        assert!(!g(b"*.kt", b"a/B.kt"));
        assert!(g(b"**/resources/**", b"m/src/main/resources/x"));
    }
}
