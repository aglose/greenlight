---
title: Roadmap
---

# Roadmap

Our goal is one local command for Android code quality, from a single edit to a release
across hundreds of modules. Teams should be able to add a check once, share it across
editors, coding agents and CI, and pay only for the local compute it uses. Built-in checks
must run without an LLM, a hosted analysis service or a per-check API fee.

The items below are proposals in priority order. See the [rule catalog](rules-and-compose.md)
and [CLI reference](cli-reference.md) for what ships today.

## Decide when each rule runs

- **After an edit**, aim for a p95 below **200 ms** for the local check on one Kotlin file
  in the [400-module benchmark](benchmarks.md#agent-loop). Count startup and diagnostic
  output. Track findings alongside elapsed time so a skipped check can’t look like a speedup.
- **On a pull request**, reuse library types from the existing build for checks that need
  them. Measure the time to first feedback separately from full-project completion.
- **Across the whole app**, run checks that need every module or resource. Import findings
  from the remaining upstream jobs into the same baseline. Compare reports before retiring
  a CI task.

## Next · One configuration for edits and CI { #next }

Today, the [fast agent setup](agents-and-editors.md#after-edit) uses a separate configuration
and disables Android lint. We want a single configuration with a mode that automatically
selects rules that can decide from the edited file alone. That would bring eligible Android
lint checks back into the loop and keep the team’s exclusions and severities in sync.

Verify each selected rule against a full run on the same file. List deferred rules and their
reasons in the report, leave their baseline entries untouched, and require the normal CI run
before merging. Compare the added coverage with the 200 ms target on every change to this mode.

### Explain why a check didn’t run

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

Both rules would start as opt-in checks with no automatic rewrite. Each decision must be
explainable from source or build facts, reproducible offline and covered by a regression test.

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
