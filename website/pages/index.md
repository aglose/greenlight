---
title: greenlight
template: home.html
version: '@VERSION@'
---

<div class="stats wrap">
  <a href="#benchmarks"><svg aria-hidden="true"><use href="./site-assets/icons.svg#bolt"></use></svg><span><strong>160–200 ms</strong>1,301 Kotlin files</span></a>
  <a href="./rules-and-compose/"><svg aria-hidden="true"><use href="./site-assets/icons.svg#stack"></use></svg><span><strong>1,169 rules</strong>Five rule families</span></a>
  <a href="./installation/"><svg aria-hidden="true"><use href="./site-assets/icons.svg#chip"></use></svg><span><strong>No JVM</strong>Native Rust binary</span></a>
  <a href="./ci-and-model/"><svg aria-hidden="true"><use href="./site-assets/icons.svg#shield"></use></svg><span><strong>One baseline</strong>Only new issues</span></a>
</div>

<section class="wrap split" id="features">
  <div>
    <h2>Five rule families.<br>One fast check.</h2>
    <p>Start with <a href="./rules-and-compose/">detekt, Android lint, compose-rules, and ktlint</a>. Turn on <a href="./own-rules/">49 additional checks</a> for leaks, wasted allocations, and Compose performance once you’ve loaded library types.</p>
    <p>Preview safe fixes with <code>greenlight fix --all --dry-run</code>. Here’s how one of them avoids building a list just to see if it’s empty.</p>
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

<section class="wrap" id="benchmarks">
  <h2>How fast is a full scan?</h2>
  <p>We timed greenlight’s detekt and ktlint checks together on a 12-core Apple M4 Pro. We compared the findings with each tool’s own report, down to the line, column, and message.</p>
  <table aria-label="Combined detekt and ktlint scans">
    <thead><tr><th>Project</th><th>Kotlin files</th><th>Scan time</th><th>Missed</th><th>Extra</th></tr></thead>
    <tbody>
      <tr><th>HomeSafe</th><td>1,301</td><td><span class="timing" style="--duration: 20%">160–200 ms</span></td><td>0</td><td>0</td></tr>
      <tr><th>Thunderbird Android</th><td>3,602</td><td><span class="timing" style="--duration: 64%">640 ms</span></td><td>7</td><td>0</td></tr>
      <tr><th>Pocket Casts</th><td>2,566</td><td><span class="timing" style="--duration: 88%">880 ms</span></td><td>11</td><td>0</td></tr>
    </tbody>
  </table>
  <p>All 18 misses came from ktlint. Android lint runs have a different scope. On HomeSafe’s app module, greenlight matched 163 of 169 findings in 478 ms, with no extra reports.</p>
  <a class="more" href="./benchmarks/">See the full results and methodology <svg class="icon"><use href="./site-assets/icons.svg#arrow"></use></svg></a>
</section>

<section class="wrap split" id="install">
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

<section class="wrap split" id="workflow">
  <h2>From your editor<br>to the pull request</h2>
  <div class="links">
    <a href="./ci-and-model/"><strong>Keep your baseline</strong>Import detekt, lint, and ktlint baselines. Run <code>greenlight check --changed-since origin/main</code> to focus on files your branch touched.</a>
    <a href="./agents-and-editors/"><strong>Use the same rules in your tools</strong>Connect Android Studio or Neovim over LSP. Give coding agents checks, fixes, and rule explanations over MCP.</a>
    <a href="./custom-rules/"><strong>Bring your own rules</strong>Write a YAML rule, load a Rust plugin, or run supported custom detekt rules directly from Kotlin source.</a>
  </div>
</section>

<section class="wrap split" id="roadmap">
  <div>
    <h2>Roadmap</h2>
    <p>These proposals share a performance goal. Disabled rules should add no work, and syntax checks should stay independent of Gradle and the JVM.</p>
    <a class="more" href="./roadmap/">Read the plan and speed criteria <svg class="icon"><use href="./site-assets/icons.svg#arrow"></use></svg></a>
  </div>
  <div class="links">
    <a href="./roadmap/#next"><strong>Next · Explain missing checks</strong>See which setting, exclusion, or missing library kept a rule from running on a file.</a>
    <a href="./roadmap/#rules"><strong>Proposed rules · UI and modules</strong>Detect blocking calls on the main thread and dependencies that cross a team’s module boundaries.</a>
    <a href="./roadmap/#research"><strong>Research · Version catalogs</strong>Find unused aliases when every consumer is known.</a>
  </div>
</section>
