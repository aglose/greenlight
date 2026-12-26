---
title: greenlight
template: home.html
version: '@VERSION@'
---

<div class="stats wrap">
  <a href="#workflow"><svg aria-hidden="true"><use href="./site-assets/icons.svg#bolt"></use></svg><span><strong>24.4 ms p95</strong>Focused Kotlin check</span></a>
  <a href="./rules-and-compose/"><svg aria-hidden="true"><use href="./site-assets/icons.svg#stack"></use></svg><span><strong>1,169 rules</strong>Five rule families</span></a>
  <a href="./agents-and-editors/"><svg aria-hidden="true"><use href="./site-assets/icons.svg#chip"></use></svg><span><strong>Runs locally</strong>No LLM calls</span></a>
  <a href="./ci-and-model/"><svg aria-hidden="true"><use href="./site-assets/icons.svg#shield"></use></svg><span><strong>One baseline</strong>For the whole team</span></a>
</div>

<section tabindex="-1" class="wrap split" id="features">
  <div>
    <h2>Five rule families.<br>One fast check.</h2>
    <p>Run <a href="./rules-and-compose/">Android lint, detekt, compose-rules, and ktlint</a> in a single Rust binary. Reuse library types from your build to enable <a href="./own-rules/">49 additional checks</a> for leaks, wasted allocations, and unnecessary Compose recompositions.</p>
    <p>This check spots an extra allocation in Kotlin. Preview the fix here or run <code>greenlight fix --all --dry-run</code> in your repo.</p>
    <a class="more" href="./cli-reference/">Explore the CLI <svg class="icon"><use href="./site-assets/icons.svg#arrow"></use></svg></a>
  </div>
  <div class="panel example">
    <div class="bar"><span>Response.kt</span><span>Kotlin</span></div>
    <pre aria-live="polite"><code><b>fun</b> <em>hasErrors</em>(codes: List&lt;Int&gt;): Boolean =
    codes.<mark>filter { it &gt;= 500 }.isNotEmpty()</mark></code></pre>
    <div class="finding">
      <strong>FilterThenAnyNone</strong>
      <p>Use <code>any</code> to stop at the first match. This predicate has no side effects, so it’s safe to skip the rest.</p>
      <button class="small" hidden aria-pressed="false">Preview fix</button>
    </div>
  </div>
</section>

<section tabindex="-1" class="wrap split" id="workflow">
  <div>
    <h2>Feedback before<br>the build finishes</h2>
    <p>On a synthetic 400-module Android app, all 50 focused Kotlin checks finished in under 200 ms. We timed the CLI step an agent can run after an edit, from startup to report.</p>
    <figure class="latency">
      <figcaption>One file · 95th percentile on a 12-core M4 Pro</figcaption>
      <div style="--ms: 24.4">detekt, compose-rules, ktlint <strong>24.4 ms</strong></div>
      <div style="--ms: 501.8">With project-wide Android lint <strong>501.8 ms</strong></div>
    </figure>
    <p>Both runs skipped type checks and agent inference. Project-wide rules can still read the whole app when you request results for just one file.</p>
    <a class="more" href="./benchmarks/#agent-loop">See how we timed it <svg class="icon"><use href="./site-assets/icons.svg#arrow"></use></svg></a>
  </div>
  <div class="links">
    <a href="./agents-and-editors/#after-edit"><strong>After each edit</strong>Run a focused Kotlin check with <code>--format agent</code>. Return the line, snippet, and available fixes to the agent. Android Studio can show diagnostics over LSP.</a>
    <a href="./ci-and-model/"><strong>On every pull request</strong>Run syntax checks while Gradle builds. Reuse the build’s library types for deeper checks and report new findings against one shared baseline.</a>
    <a href="./custom-rules/"><strong>Across the enterprise</strong>Share YAML rules across modules or reuse supported custom detekt rules from Kotlin source. Run them locally and in CI without paying for model calls.</a>
  </div>
</section>

<section tabindex="-1" class="wrap" id="benchmarks">
  <h2>What changes at app scale?</h2>
  <p>On HomeSafe, separate cold runs took 24.5–25.1 seconds for detekt and 9.8–10.9 seconds for ktlint. greenlight ran both sets of checks in 160–200 ms on the same 12-core Apple M4 Pro. Here’s how the combined scans compared with the upstream reports.</p>
  <table aria-label="Combined detekt and ktlint scans">
    <thead><tr><th>Project</th><th>Kotlin files</th><th>Scan time</th><th>Missed</th><th>Extra</th></tr></thead>
    <tbody>
      <tr><th>HomeSafe</th><td>1,301</td><td><span class="timing" style="--duration: 20%">160–200 ms</span></td><td>0</td><td>0</td></tr>
      <tr><th>Thunderbird Android</th><td>3,602</td><td><span class="timing" style="--duration: 64%">640 ms</span></td><td>7</td><td>0</td></tr>
      <tr><th>Pocket Casts</th><td>2,566</td><td><span class="timing" style="--duration: 88%">880 ms</span></td><td>11</td><td>0</td></tr>
    </tbody>
  </table>
  <p>All 18 misses came from ktlint. In a separate Android lint comparison, greenlight matched 163 of 169 HomeSafe app findings in 478 ms. Gradle’s <code>lintDebug</code> took 160 seconds. <a href="./ci-and-model/">Keep upstream jobs for gaps</a> and import their reports into the same baseline.</p>
  <a class="more" href="./benchmarks/">See the full results and methodology <svg class="icon"><use href="./site-assets/icons.svg#arrow"></use></svg></a>
</section>

<section tabindex="-1" class="wrap split" id="install">
  <div>
    <h2>Get started</h2>
    <p>Install greenlight, then run <code>init</code> at the root of your project. It reads your existing detekt YAML, <code>lint.xml</code>, and <code>.editorconfig</code> and writes a starter configuration.</p>
    <a class="more" href="./installation/">All installation options <svg class="icon"><use href="./site-assets/icons.svg#arrow"></use></svg></a>
  </div>
  <div class="panel commands">
    <div class="bar">
      <label>Install with <select disabled aria-label="Installation method">
        <option>macOS / Linux</option>
        <option>Homebrew</option>
        <option>Windows PowerShell</option>
        <option>Cargo</option>
      </select></label>
    </div>
    <div class="command"><code>curl -fsSL https://github.com/aglose/greenlight/releases/latest/download/install.sh | sh</code><button aria-label="Copy install command" hidden><svg class="icon"><use href="./site-assets/icons.svg#copy"></use></svg></button></div>
    <div class="bar">In your project</div>
    <div class="command"><code>greenlight init
greenlight check</code><button aria-label="Copy project commands" hidden><svg class="icon"><use href="./site-assets/icons.svg#copy"></use></svg></button></div>
    <span role="status"></span>
  </div>
</section>

<section tabindex="-1" class="wrap split" id="roadmap">
  <div>
    <h2>Roadmap</h2>
    <p>We want more checks that teams can afford to run on every edit. New rules should use local code and build data, require no LLM, and add no work when disabled. Our target for the focused agent check is a p95 under 200 ms.</p>
    <a class="more" href="./roadmap/">Read the plan and speed criteria <svg class="icon"><use href="./site-assets/icons.svg#arrow"></use></svg></a>
  </div>
  <div class="links">
    <a href="./roadmap/#next"><strong>Next · One setup for edits and CI</strong>Run only file-local checks after an edit. Show which rules need the full build or more context.</a>
    <a href="./roadmap/#rules"><strong>Proposed rules · UI and modules</strong>Detect blocking calls on the main thread and dependencies that cross a team’s module boundaries.</a>
    <a href="./roadmap/#research"><strong>Research · Version catalogs</strong>Find unused aliases when every consumer is known.</a>
  </div>
</section>
