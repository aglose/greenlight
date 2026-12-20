//! The baseline: the findings a project already had when it adopted the gate.
//!
//! One format for every rule, whichever tool it came from. A finding is recognised by its rule,
//! its file, the text of the line it is on (whitespace aside) and, where several findings share
//! all three, its place among them. Line numbers are not part of it, so code moving up or down a
//! file changes nothing; editing a line that had a finding makes that finding new again, which is
//! the moment to fix it.
//!
//! The file is text, sorted, one line per (file, rule) with that pair's fingerprints, so a merge
//! conflict in it is as local as the change that caused it.
//!
//! A fingerprint taken from another tool's report (`--import-lint`, `[import]`) follows a marker of
//! that tool on its rule's line (`GuardedBy @lint 1033cc4f`). Such an entry is judged only by a run
//! that read a report of that tool; any other run holds it, and a rewrite carries it as it is, so a
//! job without the report does not drop what a job with it accepted.
//!
//! After them, a section of `#pending` lines (they are comments to a reader that does not know
//! them): entries imported from the baselines of detekt, lint and ktlint for rules greenlight does
//! not run. They are kept as the other tool wrote them and apply, the other tool's way, once the
//! rule runs (`crate::baseline_import`).

use crate::baseline_import::Foreign;
use crate::engine::{Finding, Run};
use crate::rules::Origin;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::Path;

pub const HEADER: &str = "# greenlight baseline v1";

/// The markers of imported fingerprints, in the order a rule's line lists them.
const MARKERS: [(Origin, &str); 3] = [(Origin::Detekt, "@detekt"), (Origin::Lint, "@lint"), (Origin::Ktlint, "@ktlint")];

/// Every tool a report can be imported from: a run that read them all judges every entry.
pub const EVERY_REPORT: [Origin; 3] = [Origin::Detekt, Origin::Lint, Origin::Ktlint];

/// One fingerprint, and the tool whose report its finding came from (`None`: greenlight's own).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Print {
    fp: u32,
    from: Option<Origin>,
}

impl Print {
    /// Whether a run that read the reports of `read` leaves this entry alone: it was imported, and
    /// no report of its tool was read.
    fn held(&self, read: &[Origin]) -> bool {
        self.from.is_some_and(|o| !read.contains(&o))
    }
}

#[derive(Default)]
pub struct Baseline {
    /// (file, rule) -> fingerprints, with repeats.
    entries: HashMap<(String, String), Vec<Print>>,
    pub count: usize,
    /// Entries of other tools' baselines, for rules that did not run when they were imported.
    pub pending: Vec<Foreign>,
}

/// The fingerprint of each finding of a run, in the run's order: the line's anchor mixed with the
/// finding's ordinal among those of the same rule on an identical line in the same file.
pub fn fingerprints(run: &Run) -> Vec<u32> {
    let mut seen: HashMap<(u32, u16, u32), u32> = HashMap::new();
    run.findings
        .iter()
        .map(|f| {
            let n = seen.entry((f.file, f.rule, f.anchor)).or_insert(0);
            let ordinal = *n;
            *n += 1;
            // Mix the ordinal in so that a second identical line is a second entry.
            f.anchor ^ ordinal.wrapping_mul(0x9E3779B1)
        })
        .collect()
}

impl Baseline {
    pub fn load(path: &Path) -> Result<Baseline, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut b = Baseline::default();
        let mut file = String::new();
        for line in text.lines() {
            if let Some(p) = Foreign::decode(line) {
                b.pending.push(p);
                continue;
            }
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("  ") {
                let mut parts = rest.split(' ');
                let rule = parts.next().unwrap_or("").to_string();
                // A marker applies to the fingerprints after it. Versions before markers skip a
                // token that is not hex, so they read a marked entry as an unmarked one.
                let mut from = None;
                let mut prints: Vec<Print> = Vec::new();
                for p in parts {
                    if p.starts_with('@') {
                        // One this version does not know (a later one's) marks nothing.
                        from = MARKERS.iter().find(|(_, m)| *m == p).map(|(o, _)| *o);
                    } else if let Ok(fp) = u32::from_str_radix(p, 16) {
                        prints.push(Print { fp, from });
                    }
                }
                b.count += prints.len();
                b.entries.entry((file.clone(), rule)).or_default().extend(prints);
            } else {
                file = line.to_string();
            }
        }
        Ok(b)
    }

    /// Write a run's findings as a baseline.
    pub fn write(run: &Run, path: &Path) -> std::io::Result<usize> {
        Baseline::write_keeping(run, path, &[], None, &EVERY_REPORT).map(|(n, _)| n)
    }

    /// The pending entries of the baseline at `path` (if there is one) whose rule still does not
    /// run: what a rewritten baseline must keep. Entries of a rule that runs now are dropped; the
    /// run's own findings stand for them.
    pub fn carried(path: &Path, active: &dyn Fn(Origin, &str) -> bool) -> Vec<Foreign> {
        match Baseline::load(path) {
            Ok(b) => b.pending.into_iter().filter(|e| !active(e.origin(), e.rule())).collect(),
            Err(_) => Vec::new(),
        }
    }

    /// `write`, with pending entries added after the fingerprints, and the imported entries of `old`
    /// that a run reading the reports of `read` holds (and matches nothing of) carried as they are.
    /// Returns (findings written, entries carried).
    pub fn write_keeping(run: &Run, path: &Path, pending: &[Foreign], old: Option<&Baseline>, read: &[Origin]) -> std::io::Result<(usize, usize)> {
        let prints = fingerprints(run);
        let mut b = Baseline::default();
        let carried = old.map_or_else(Vec::new, |old| old.held_left(run, &prints, read, &|_| true));
        for (i, f) in run.findings.iter().enumerate() {
            b.entries.entry(key_of(run, f)).or_default().push(Print { fp: prints[i], from: imported_from(run, f) });
        }
        let kept = carried.len();
        for (k, p) in carried {
            b.entries.entry(k).or_default().push(p);
        }
        for v in b.entries.values_mut() {
            v.sort_by_key(|p| p.fp);
        }
        b.pending = pending.to_vec();
        b.save(path)?;
        Ok((run.findings.len(), kept))
    }

    /// The imported entries of files `pick` picks that a run reading the reports of `read` holds,
    /// less those a finding of `run` matches (the run writes it, marked by what it is now). The
    /// entries the run judges take their findings first, as `diff` matches them: a held entry
    /// beside one of greenlight's own with the same fingerprint is carried.
    fn held_left(&self, run: &Run, prints: &[u32], read: &[Origin], pick: &dyn Fn(&str) -> bool) -> Vec<((String, String), Print)> {
        let mut found: HashMap<(&str, &str), Vec<u32>> = HashMap::new();
        for (i, f) in run.findings.iter().enumerate() {
            found.entry((run.files[f.file as usize].rel.as_str(), run.metas[f.rule as usize].id)).or_default().push(prints[i]);
        }
        let mut out = Vec::new();
        for ((file, rule), v) in &self.entries {
            if !pick(file) {
                continue;
            }
            let mut list = found.get_mut(&(file.as_str(), rule.as_str()));
            if let Some(l) = list.as_mut() {
                for p in v.iter().filter(|p| !p.held(read)) {
                    if let Some(at) = l.iter().position(|&fp| fp == p.fp) {
                        l.swap_remove(at);
                    }
                }
            }
            for p in v.iter().filter(|p| p.held(read)) {
                match list.as_mut().and_then(|l| l.iter().position(|&fp| fp == p.fp).map(|at| (l, at))) {
                    Some((l, at)) => {
                        l.swap_remove(at);
                    }
                    None => out.push(((file.clone(), rule.clone()), *p)),
                }
            }
        }
        out
    }

    /// Add the fingerprints of the findings `which` (indices into the run) that it does not hold.
    pub fn add_findings(&mut self, run: &Run, which: &[usize]) {
        let prints = fingerprints(run);
        for &i in which {
            let f = &run.findings[i];
            let v = self.entries.entry(key_of(run, f)).or_default();
            if !v.iter().any(|p| p.fp == prints[i]) {
                v.push(Print { fp: prints[i], from: imported_from(run, f) });
                self.count += 1;
            }
        }
    }

    pub fn add_pending(&mut self, e: Foreign) {
        if !self.pending.contains(&e) {
            self.pending.push(e);
        }
    }

    /// Write the baseline sorted by file and rule. On a rule's line, greenlight's own fingerprints
    /// come first, then each tool's imported ones after its marker, each in the order held.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut files: BTreeMap<&str, BTreeMap<&str, &Vec<Print>>> = BTreeMap::new();
        for ((file, rule), v) in &self.entries {
            if !v.is_empty() {
                files.entry(file).or_default().insert(rule, v);
            }
        }
        let mut out = String::from(HEADER);
        out.push('\n');
        for (file, rules) in files {
            out.push_str(file);
            out.push('\n');
            for (rule, prints) in rules {
                out.push_str("  ");
                out.push_str(rule);
                for p in prints.iter().filter(|p| p.from.is_none()) {
                    let _ = write!(out, " {:08x}", p.fp);
                }
                for (o, marker) in MARKERS {
                    let mut marked = prints.iter().filter(|p| p.from == Some(o)).peekable();
                    if marked.peek().is_some() {
                        out.push(' ');
                        out.push_str(marker);
                    }
                    for p in marked {
                        let _ = write!(out, " {:08x}", p.fp);
                    }
                }
                out.push('\n');
            }
        }
        for p in &self.pending {
            out.push_str(&p.encode());
            out.push('\n');
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, out)
    }

    /// `diff`'s answer, further: the pending entries hold the findings they hold (each tool's
    /// way) among the new ones. Pending entries of a rule that runs and holds nothing now count as
    /// no longer found.
    ///
    /// `targeted`: a targeted run's files (`check FILE…`, `--changed-since`); an entry counts as
    /// gone only if the file it names is surely one of them (`Foreign::names_file`).
    pub fn diff_pending(&self, run: &Run, root: &Path, active: &dyn Fn(Origin, &str) -> bool, fresh: Vec<usize>, stale: usize, targeted: Option<&dyn Fn(&str) -> bool>) -> (Vec<usize>, usize) {
        self.diff_pending_judging(run, root, active, fresh, stale, targeted, true)
    }

    /// `diff_pending`; with `natives` false (`--imported-only`), only the entries of rules
    /// greenlight does not run are judged.
    #[allow(clippy::too_many_arguments)]
    pub fn diff_pending_judging(
        &self,
        run: &Run,
        root: &Path,
        active: &dyn Fn(Origin, &str) -> bool,
        fresh: Vec<usize>,
        stale: usize,
        targeted: Option<&dyn Fn(&str) -> bool>,
        natives: bool,
    ) -> (Vec<usize>, usize) {
        if self.pending.is_empty() {
            return (fresh, stale);
        }
        let mut avail = vec![false; run.findings.len()];
        for &i in &fresh {
            avail[i] = true;
        }
        let (outcomes, covered) = crate::baseline_import::apply(&self.pending, run, root, active, &avail);
        let judged = |e: &Foreign| targeted.is_none_or(|t| e.names_file(root, t)) && (natives || !active(e.origin(), e.rule()));
        let gone = outcomes.iter().zip(&self.pending).filter(|(o, e)| !o.inactive && o.hits == 0 && judged(e)).count();
        (fresh.into_iter().filter(|&i| !covered[i]).collect(), stale + gone)
    }

    /// Whether the baseline holds an entry (its own, not an imported tool's) that `pick(file, rule)`
    /// picks and that a rewrite from a run reading the reports of `read` would not carry (an
    /// imported entry whose tool's report the run did not read is carried).
    pub fn holds_any(&self, pick: &dyn Fn(&str, &str) -> bool, read: &[Origin]) -> bool {
        self.entries.iter().any(|((f, r), v)| v.iter().any(|p| !p.held(read)) && pick(f, r))
    }

    /// Whether the baseline holds an entry (its own) that `pick(file, rule)` picks and no finding
    /// of `run` matches: one a baseline written from the run would drop.
    pub fn unmatched_any(&self, run: &Run, pick: &dyn Fn(&str, &str) -> bool) -> bool {
        let mut left: HashMap<(&str, &str), Vec<u32>> = HashMap::new();
        for ((file, rule), v) in &self.entries {
            if !v.is_empty() && pick(file, rule) {
                left.insert((file.as_str(), rule.as_str()), v.iter().map(|p| p.fp).collect());
            }
        }
        if left.is_empty() {
            return false;
        }
        let prints = fingerprints(run);
        for (i, f) in run.findings.iter().enumerate() {
            let key = (run.files[f.file as usize].rel.as_str(), run.metas[f.rule as usize].id);
            if let Some(v) = left.get_mut(&key) {
                if let Some(at) = v.iter().position(|&p| p == prints[i]) {
                    v.swap_remove(at);
                }
            }
        }
        left.values().any(|v| !v.is_empty())
    }

    /// Split a run's findings into those the baseline already holds and those it doesn't. Returns
    /// (indices of new findings, number of baseline entries that matched nothing).
    pub fn diff(&self, run: &Run) -> (Vec<usize>, usize) {
        self.diff_judging(run, &|_, _| true, &EVERY_REPORT)
    }

    /// `diff`, counting as gone only the unmatched entries `judged(file, rule)` says the run
    /// looked for: the entries of a rule that was off (`--no-types` turns the rules that need
    /// types off), or of a file a targeted run does not report on, are held, not reported gone.
    /// So are imported entries of a tool none of whose reports the run read (`read`). Matching
    /// does not look at where an entry came from.
    pub fn diff_judging(&self, run: &Run, judged: &dyn Fn(&str, &str) -> bool, read: &[Origin]) -> (Vec<usize>, usize) {
        self.diff_some(run, judged, read, true)
    }

    /// `diff_judging` for `--imported-only`: findings are matched as the full run matches them, but
    /// only imported entries are judged; greenlight's own entries are held.
    pub fn diff_imported(&self, run: &Run, judged: &dyn Fn(&str, &str) -> bool, read: &[Origin]) -> (Vec<usize>, usize) {
        self.diff_some(run, judged, read, false)
    }

    /// `diff_judging`, judging greenlight's own entries only when `natives`.
    fn diff_some(&self, run: &Run, judged: &dyn Fn(&str, &str) -> bool, read: &[Origin], natives: bool) -> (Vec<usize>, usize) {
        let prints = fingerprints(run);
        let mut left: HashMap<(&str, &str), Vec<Print>> = HashMap::with_capacity(self.entries.len());
        for ((file, rule), v) in &self.entries {
            left.insert((file.as_str(), rule.as_str()), v.clone());
        }
        let mut fresh = Vec::new();
        let mut matched = 0usize;
        for (i, f) in run.findings.iter().enumerate() {
            let key = (run.files[f.file as usize].rel.as_str(), run.metas[f.rule as usize].id);
            let hit = left.get_mut(&key).and_then(|v| v.iter().position(|p| p.fp == prints[i]).map(|at| v.swap_remove(at)));
            if hit.is_some() {
                matched += 1;
            } else {
                fresh.push(i);
            }
        }
        // Entries not judged: neither matched nor gone.
        let unjudged: usize = left
            .iter()
            .map(|((file, rule), v)| if judged(file, rule) { v.iter().filter(|p| p.held(read) || (!natives && p.from.is_none())).count() } else { v.len() })
            .sum();
        (fresh, self.count - matched - unjudged)
    }

    /// Drop baseline entries (fingerprints and `#pending`) that match nothing in `run`, without
    /// adding any new findings. Entries where `judged(file, rule)` is false (e.g. rules off via
    /// `--no-types`, or files outside a targeted prune), and imported entries of a tool none of
    /// whose reports the run read (`read`), are preserved untouched. An entry a finding matches is
    /// marked by what that finding is now (a rule ported since: greenlight's own). Returns the
    /// number of stale entries removed.
    pub fn prune(
        &mut self,
        run: &Run,
        root: &Path,
        active: &dyn Fn(Origin, &str) -> bool,
        judged: &dyn Fn(&str, &str) -> bool,
        read: &[Origin],
        targeted: Option<&dyn Fn(&str) -> bool>,
    ) -> usize {
        let prints = fingerprints(run);
        let mut avail: HashMap<(String, String), Vec<(usize, u32)>> = HashMap::new();
        for (i, f) in run.findings.iter().enumerate() {
            avail.entry(key_of(run, f)).or_default().push((i, prints[i]));
        }
        let mut used = vec![false; run.findings.len()];
        let mut removed = 0usize;
        let mut kept_count = 0usize;
        self.entries.retain(|(file, rule), v| {
            if !judged(file, rule) {
                kept_count += v.len();
                return !v.is_empty();
            }
            let key = (file.clone(), rule.clone());
            let mut kept = Vec::with_capacity(v.len());
            for &p in v.iter() {
                let matched = avail.get_mut(&key).and_then(|list| {
                    let pos = list.iter().position(|&(_, fp)| fp == p.fp)?;
                    let (idx, _) = list.swap_remove(pos);
                    Some(idx)
                });
                if let Some(idx) = matched {
                    used[idx] = true;
                    kept.push(Print { fp: p.fp, from: imported_from(run, &run.findings[idx]) });
                } else if p.held(read) {
                    kept.push(p);
                } else {
                    removed += 1;
                }
            }
            *v = kept;
            kept_count += v.len();
            !v.is_empty()
        });
        self.count = kept_count;

        if !self.pending.is_empty() {
            let avail_for_pending: Vec<bool> = used.iter().map(|&u| !u).collect();
            let (outcomes, _) = crate::baseline_import::apply(&self.pending, run, root, active, &avail_for_pending);
            let mut next_pending = Vec::with_capacity(self.pending.len());
            for (o, e) in outcomes.into_iter().zip(std::mem::take(&mut self.pending)) {
                let is_judged = targeted.is_none_or(|t| e.names_file(root, t));
                if !o.inactive && o.hits == 0 && is_judged {
                    removed += 1;
                } else {
                    next_pending.push(e);
                }
            }
            self.pending = next_pending;
        }
        removed
    }

    /// Replace baseline entries ONLY for files where `in_scope(file)` is true with the findings of
    /// `run` in those files, preserving all entries for other files, pending entries for
    /// inactive rules (or out-of-scope files), and imported entries of a tool none of whose reports
    /// the run read (`read`) that no finding matches. Returns `(written_in_scope, total_entries)`.
    pub fn update_targeted(&mut self, run: &Run, root: &Path, active: &dyn Fn(Origin, &str) -> bool, in_scope: &dyn Fn(&str) -> bool, read: &[Origin]) -> (usize, usize) {
        let prints = fingerprints(run);
        let carried = self.held_left(run, &prints, read, in_scope);
        self.entries.retain(|(file, _), _| !in_scope(file));
        self.pending.retain(|e| !active(e.origin(), e.rule()) || !e.names_file(root, in_scope));
        let mut written = 0usize;
        for (i, f) in run.findings.iter().enumerate() {
            let rel = &run.files[f.file as usize].rel;
            if !in_scope(rel) {
                continue;
            }
            self.entries.entry(key_of(run, f)).or_default().push(Print { fp: prints[i], from: imported_from(run, f) });
            written += 1;
        }
        for (k, p) in carried {
            self.entries.entry(k).or_default().push(p);
        }
        self.count = self.entries.values().map(Vec::len).sum();
        (written, self.count)
    }

    /// `baseline --imported-only`: replace the imported entries of the tools whose reports `run`
    /// read (`read`) with the run's imported findings. greenlight's own entries stay as they are,
    /// and so do imported entries of other tools, and those a finding of greenlight's own matches
    /// that no own entry does (a rule ported since; a full rewrite unmarks them). An unmarked entry
    /// that none of greenlight's own findings matches and an imported one does (a baseline written
    /// before markers) is that finding's: it is written again, marked, but only where the run
    /// looked for its rule (`judged(file, rule)`): an entry of a rule that did not run there
    /// (`--no-types`, a stale model) is greenlight's own and stays unmarked. Returns the number of
    /// imported findings written.
    pub fn rewrite_imported(&mut self, run: &Run, read: &[Origin], judged: &dyn Fn(&str, &str) -> bool) -> usize {
        let prints = fingerprints(run);
        let mut own: HashMap<(String, String), Vec<u32>> = HashMap::new();
        let mut imported: HashMap<(String, String), Vec<u32>> = HashMap::new();
        for (i, f) in run.findings.iter().enumerate() {
            let into = if imported_from(run, f).is_none() { &mut own } else { &mut imported };
            into.entry(key_of(run, f)).or_default().push(prints[i]);
        }
        let take = |list: &mut Vec<u32>, fp: u32| list.iter().position(|&p| p == fp).map(|at| list.swap_remove(at)).is_some();
        for (key, v) in self.entries.iter_mut() {
            let mut left = own.remove(key).unwrap_or_default();
            let mut theirs = imported.remove(key).unwrap_or_default();
            // greenlight's own findings take the unmarked entries first, then the marked ones. A
            // marked entry of a report read is that report's to write again, below.
            let mut keep: Vec<bool> = v.iter().map(|p| p.from.is_none() && take(&mut left, p.fp)).collect();
            for (k, p) in keep.iter_mut().zip(v.iter()).filter(|(_, p)| p.from.is_some()) {
                *k = p.held(read) || take(&mut left, p.fp);
                if !*k {
                    take(&mut theirs, p.fp);
                }
            }
            // An unmarked entry no finding of greenlight's own takes, and an imported one does (a
            // baseline written before markers), is written again marked.
            for (k, p) in keep.iter_mut().zip(v.iter()).filter(|(_, p)| p.from.is_none()) {
                if !*k {
                    *k = !judged(&key.0, &key.1) || !take(&mut theirs, p.fp);
                }
            }
            let mut kept = keep.into_iter();
            v.retain(|_| kept.next().unwrap_or(true));
        }
        let mut written = 0usize;
        for (i, f) in run.findings.iter().enumerate() {
            if let Some(from) = imported_from(run, f) {
                self.entries.entry(key_of(run, f)).or_default().push(Print { fp: prints[i], from: Some(from) });
                written += 1;
            }
        }
        // greenlight's own fingerprints keep their order; the imported ones are sorted.
        for v in self.entries.values_mut() {
            v.sort_by_key(|p| p.from.map(|_| p.fp));
        }
        self.count = self.entries.values().map(Vec::len).sum();
        written
    }

    /// Filter `expected` (from an external tool's report) for `parity --baseline`, dropping every
    /// expected finding already held by this baseline — either because it matched a baselined
    /// finding of `run` (`baselined_run`), or because its line fingerprint is in `self.entries`.
    pub fn filter_expected(
        &self,
        expected: Vec<crate::oracle::Expected>,
        root: &Path,
        baselined_run: &HashMap<(String, String, u32), usize>,
    ) -> Vec<crate::oracle::Expected> {
        let mut run_held = baselined_run.clone();
        let mut left: HashMap<(String, String), Vec<u32>> = self.entries.iter().map(|(k, v)| (k.clone(), v.iter().map(|p| p.fp).collect())).collect();
        let mut file_cache: HashMap<String, Vec<u8>> = HashMap::new();
        let mut seen: HashMap<(String, String, u32), u32> = HashMap::new();
        let mut out = Vec::with_capacity(expected.len());
        for e in expected {
            let key = (e.file.clone(), e.rule.clone(), e.line);
            if let Some(rem) = run_held.get_mut(&key).filter(|r| **r > 0) {
                *rem -= 1;
                continue;
            }
            let fk = (e.file.clone(), e.rule.clone());
            if e.line > 0 && left.contains_key(&fk) {
                let bytes = file_cache
                    .entry(e.file.clone())
                    .or_insert_with(|| {
                        let mut b = std::fs::read(root.join(&e.file)).unwrap_or_default();
                        crate::engine::normalize_line_ends(&mut b);
                        b
                    });
                if let Some(line_bytes) = bytes.split(|&c| c == b'\n').nth((e.line - 1) as usize) {
                    let anchor = hash_line(line_bytes);
                    let ord = seen.entry((e.file.clone(), e.rule.clone(), anchor)).or_insert(0);
                    let fp = anchor ^ (*ord).wrapping_mul(0x9E3779B1);
                    *ord += 1;
                    if let Some(v) = left.get_mut(&fk) {
                        if let Some(pos) = v.iter().position(|&p| p == fp) {
                            v.swap_remove(pos);
                            continue;
                        }
                    }
                }
            }
            out.push(e);
        }
        out
    }
}

/// A finding's (file, rule), as the baseline keys its entries.
fn key_of(run: &Run, f: &Finding) -> (String, String) {
    (run.files[f.file as usize].rel.clone(), run.metas[f.rule as usize].id.to_string())
}

/// The tool whose report a finding was taken from, if it was imported (`crate::import::merge`).
fn imported_from(run: &Run, f: &Finding) -> Option<Origin> {
    crate::import::imported_from(run.metas[f.rule as usize])
}

/// FNV-1a over a source line's bytes, skipping ASCII whitespace (` `, `\t`, `\r`, `\n`).
pub fn hash_line(line: &[u8]) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for &b in line {
        if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
            continue;
        }
        h ^= b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

pub fn describe(f: &Finding, run: &Run) -> String {
    if f.line == 0 {
        return format!("{}: {} [{}]", run.files[f.file as usize].rel, f.msg, run.metas[f.rule as usize].id);
    }
    format!("{}:{}:{}: {} [{}]", run.files[f.file as usize].rel, f.line, f.col, f.msg, run.metas[f.rule as usize].id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("greenlight-baseline-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_baseline_with_markers_and_pending_lines_round_trips() {
        let text = "# greenlight baseline v1\n\
                    src/main/java/a/Bar.kt\n  \
                    standard:no-semi @ktlint deadbeef\n\
                    src/main/java/a/Foo.kt\n  \
                    DefaultLocale 11aa22bb @lint 9d01ce45\n  \
                    EmptyFunctionBlock 0a22f9d0 0b22f9d0\n  \
                    GuardedBy @lint 9d01ce45 1033cc4f\n  \
                    Mixed 00000001 @detekt 00000002 @lint 00000003 @ktlint 00000004\n\
                    #pending\tlint\tapp\tGuardedBy\tsrc/main/java/a/Baz.kt\tAccess guarded by lock\t\n\
                    #pending\tktlint\t\tstandard:no-semi\ta.kt\t3\t9\n";
        let dir = temp("round-trip");
        let (from, to) = (dir.join("in.txt"), dir.join("out.txt"));
        std::fs::write(&from, text).unwrap();
        let b = Baseline::load(&from).unwrap();
        assert_eq!(b.count, 11);
        assert_eq!(b.pending.len(), 2);
        b.save(&to).unwrap();
        assert_eq!(std::fs::read_to_string(&to).unwrap(), text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_marker_reads_as_nothing_to_a_version_before_markers() {
        // What `load` did with each token after the rule before markers existed.
        let old = |line: &str| -> Vec<u32> { line.split(' ').skip(1).filter_map(|p| u32::from_str_radix(p, 16).ok()).collect() };
        assert_eq!(old("GuardedBy @lint 9d01ce45 @detekt 00000002 @ktlint 00000003"), [0x9d01ce45, 2, 3]);
    }

    #[test]
    fn an_imported_entry_is_held_unless_its_tool_was_read() {
        let dir = temp("held");
        let path = dir.join("b.txt");
        std::fs::write(&path, "# greenlight baseline v1\nA.kt\n  R 00000001 @lint 00000002\n  S @detekt 00000003\n").unwrap();
        let b = Baseline::load(&path).unwrap();
        let run = Run { files: Vec::new(), metas: Vec::new(), severities: Vec::new(), findings: Vec::new(), stats: Default::default(), lint_held: Vec::new(), fixes: Vec::new() };
        assert_eq!(b.diff_judging(&run, &|_, _| true, &[]).1, 1);
        assert_eq!(b.diff_judging(&run, &|_, _| true, &[Origin::Lint]).1, 2);
        assert_eq!(b.diff_judging(&run, &|_, _| true, &EVERY_REPORT).1, 3);
        assert_eq!(b.diff(&run).1, 3);
        assert!(!b.holds_any(&|_, r| r == "S", &[Origin::Lint]));
        assert!(b.holds_any(&|_, r| r == "S", &[Origin::Detekt]));
        let mut pruned = Baseline::load(&path).unwrap();
        assert_eq!(pruned.prune(&run, &dir, &|_, _| true, &|_, _| true, &[Origin::Lint], None), 2);
        pruned.save(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# greenlight baseline v1\nA.kt\n  S @detekt 00000003\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn imported_only_judges_the_imported_entries_of_the_reports_read() {
        let dir = temp("imported-only");
        let path = dir.join("b.txt");
        let text = "# greenlight baseline v1\nA.kt\n  R 00000001 @lint 00000002\n  S @detekt 00000003\n";
        std::fs::write(&path, text).unwrap();
        let b = Baseline::load(&path).unwrap();
        let run = Run { files: Vec::new(), metas: Vec::new(), severities: Vec::new(), findings: Vec::new(), stats: Default::default(), lint_held: Vec::new(), fixes: Vec::new() };
        assert_eq!(b.diff_imported(&run, &|_, _| true, &[Origin::Lint]).1, 1);
        assert_eq!(b.diff_imported(&run, &|_, _| true, &EVERY_REPORT).1, 2);
        assert_eq!(b.diff_imported(&run, &|_, _| true, &[]).1, 0);
        // The lint report found nothing: its entry goes, the others stay.
        let mut rewritten = Baseline::load(&path).unwrap();
        assert_eq!(rewritten.rewrite_imported(&run, &[Origin::Lint], &|_, _| true), 0);
        rewritten.save(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# greenlight baseline v1\nA.kt\n  R 00000001\n  S @detekt 00000003\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
