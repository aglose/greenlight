plugins {
    kotlin("jvm") version "2.2.10"
}

// lint 9.6, the version of greenlight's lint oracles (docs/PORTING-LINT.md).
val lintVersion = "32.6.0-alpha02"

kotlin { jvmToolchain(17) }

dependencies {
    compileOnly("com.android.tools.lint:lint-api:$lintVersion")
    testImplementation("com.android.tools.lint:lint-api:$lintVersion")
    testImplementation("com.android.tools.lint:lint-tests:$lintVersion")
    testImplementation("junit:junit:4.13.2")
}

// The adapter is one source file, used as a team would use it: added to the test sources.
sourceSets.test { java.srcDir("../adapter") }

tasks.test {
    // The export runs only when asked for: -PgreenlightLintExport=DIR. The directory is emptied
    // first, so that a case deleted or renamed since the last export does not linger.
    val export = providers.gradleProperty("greenlightLintExport").orNull
    if (export != null) {
        val dir = file(export)
        systemProperty("greenlight.lintExport", dir.absolutePath)
        if (providers.gradleProperty("greenlightLintExportValidateOptions").orNull?.equals("true", ignoreCase = true) == true) {
            systemProperty("greenlight.lintExport.validateOptions", "true")
        }
        outputs.upToDateWhen { false }
        doFirst { delete(dir) }
    }
}
