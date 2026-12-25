---
title: Roadmap
---

# Roadmap

These are proposals for greenlight. The order reflects what we’d try first. For what you can
run today, see the [rule catalog](rules-and-compose.md) and [CLI reference](cli-reference.md).

## Next · Explain why a check didn’t run { #next }

Today, `greenlight explain FilterThenAnyNone` describes the rule. A proposed
`--file app/src/main/kotlin/Response.kt` option would answer a more specific question.
Was the rule enabled for this file, and did it have the library types it needed?

- Show the effective setting and its source, the first matching exclusion, or a missing or stale model.
  If the rule was eligible, say so. Eligibility alone can’t explain a missing finding.
- Reuse the configuration and file-selection logic. Read only the requested file and model
  metadata. Collect no trace during ordinary checks.
- Test against the real check’s selection decisions for nested modules, generated files,
  disabled rule sets, stale models and runs without types.

A second step would let reviewers **show findings on edited lines**. Filter the final results
by Git diff ranges after checking the changed files in context. Keep the full check’s exit status
and baseline accounting, and show a count of hidden findings. Compare the filtered set with a
full report on renames, deletions and multiline findings. Only read the diff when requested.

## Proposed rules { #rules }

Both rules would start as opt-in checks with no automatic rewrite.

### BlockingCallOnMainDispatcher

Flag a known blocking call such as `InputStream.read()` inside an explicit
`withContext(Dispatchers.Main)`. A UI freeze is easier to prevent at review time than to
reproduce on a device.

Start with resolved platform methods and a proven main dispatcher. Skip unknown receivers,
nested callbacks and work moved to `Dispatchers.IO`. Reuse the existing typed traversal,
consult the method list only for matching call names and avoid a project-wide call graph.
Test direct calls alongside shadowed methods and dispatcher switches.

### ModuleBoundary

Let a team forbid direct dependencies between feature implementations while allowing their
public APIs. For example, `:checkout:impl` could use `:cart:api` but could not depend on
`:cart:impl`. Report the exact dependency and the policy it violates.

Read direct edges from an existing, complete project model. Skip tests and ambiguous edges.
A missing, partial or stale model must never trigger a finding. With no policy, skip the graph
entirely. Verify allowed edges, test-only dependencies and variant-specific models before
considering transitive checks.

## Research · UnusedVersionCatalogEntry { #research }

Can greenlight prove a Gradle version-catalog alias is unused? Start with full runs on
self-contained Kotlin DSL builds. Reuse parsed scripts and catalog data. Trace bundles,
version references, normalized accessors, literal lookups, convention plugins and included builds.

Dynamic lookups, shared catalogs, Groovy consumers or incomplete inputs make absence hard
to prove. Skip those catalogs and all targeted runs. Review each candidate by hand on two
real projects. Drop the idea if it needs another source scan or reports a used alias.

## How we protect speed and accuracy

1. **Measure against the same base.** Use the existing
   [400-module benchmark](https://github.com/aglose/greenlight/tree/main/bench/synth)
   with the `perf` label. Compare release binaries in eight interleaved rounds. Cover full,
   syntax-only, changed-file, cold-cache, baseline and fix runs. Record peak memory as well as time.
2. **Test off and on.** Disabled features should add no work. Measure each enabled rule on
   clean code and on code with findings. Keep syntax checks free of type resolution, source
   caches, Gradle and JVM startup.
3. **Hold regressions.** The current benchmark flags a scenario when the median paired
   slowdown exceeds 5%, the lower quartile exceeds 2.5%, and the median increase exceeds
   20 ms after confirmation. Investigate smaller repeatable slowdowns as well.
4. **Check the findings.** Compare existing results before and after. For upstream rules,
   preserve the file, line, column and message with no extra findings. For original rules,
   add positive and negative fixtures and review real-world results. Stay silent where
   the evidence is incomplete.

See the [measured results](benchmarks.md) and the
[engineering plan](https://github.com/aglose/greenlight/blob/main/docs/PLAN.md#speed-rules).
