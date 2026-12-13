// greenlight VERSION lint hand-off: `greenlight rules --lint-handoff --format gradle-kts`.
//
// Disables the lint issues greenlight checks itself under this configuration (2 ids), so lint runs
// only the others, as the project's lint.xml and lint { } decide. Sets abortOnError = false:
// greenlight gates the report. A lint baseline the build sets stays in effect (AGP cannot unset
// it): take it over with `greenlight baseline --import lint-baseline.xml` and remove it from the
// build.
//
//   ./gradlew lintDebug
//
// lintDebug runs in each Android module without product flavors, and writes
// build/reports/lint-results-debug.xml there, with absolute paths. A module with flavors has only
// lint<Flavor>Debug (build/reports/lint-results-<flavor>Debug.xml), and a com.android.lint module
// only lint (build/reports/lint-results.xml): name those tasks too, or lint does not run there,
// and --require-imports does not notice. Read the reports back in the same job:
//
//   greenlight check . --imported-only --require-imports --import-lint '**/build/reports/lint-results*.xml'
//
// or name each one in greenlight.toml:
//
//   [import]
//   lint = ["app/build/reports/lint-results-debug.xml"]
//   required = true
//
// The ids are AGP 9.6's lint's. A lint that does not know one reports UnknownIssueId at the
// module's build file. UnknownIssueId itself is never disabled: one for an id of the project's own
// lint options is still reported.
//
// Note: Made with --classpath: the 1 handed-off checks that need the libraries' types or the model
// run fully only with it. The job that runs `greenlight check` needs it too; if it has none, make
// this list without it.
//
// Note: --keep: DefaultLocale stay with lint.
//
// In each Android module's build.gradle.kts (a com.android.lint module: the lint { } block alone).
// A module that gets its lint options from a convention plugin needs them there instead.
android {
    lint {
        disable += listOf(
            "CommitPrefEdits",
            "HardcodedText",
        )
        abortOnError = false
    }
}
