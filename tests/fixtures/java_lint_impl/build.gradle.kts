plugins {
    java
    id("com.android.lint") version "9.6.0-alpha08"
}
dependencies { compileOnly("com.android.tools.lint:lint-api:32.6.0-alpha08") }
lint {
    checkOnly.add("LintImplUseKotlin")
    abortOnError = false
    absolutePaths = false
    xmlReport = true
}
