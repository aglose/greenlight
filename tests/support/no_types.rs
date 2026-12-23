//! What `--no-types` promises, for the tests that run a fixture with types and without.

/// How a run without types (`fast`) breaks its promise to the run with them (`all`), each run's
/// findings as sorted lines, `rule` the rule of a line: it reports what the other does not, or
/// misses a finding of a rule it ran. A rule with a part in the second pass is off whole, never
/// reporting from its first part alone.
pub fn broken_promises(at: &str, all: &[String], fast: &[String], rule: impl Fn(&str) -> Option<&str>) -> Vec<String> {
    let mut broken = Vec::new();
    for l in fast.iter().filter(|l| all.binary_search(l).is_err()) {
        broken.push(format!("{at}: --no-types reported what the run with types does not: {l}"));
    }
    let on: std::collections::HashSet<&str> = fast.iter().filter_map(|l| rule(l)).collect();
    for l in all.iter().filter(|l| rule(l).is_some_and(|r| on.contains(r)) && fast.binary_search(l).is_err()) {
        broken.push(format!("{at}: --no-types missed a finding of a rule it ran: {l}"));
    }
    broken
}
