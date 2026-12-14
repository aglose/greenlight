plugins {
    kotlin("jvm") version "2.2.10"
}

// lint 9.6, the version of greenlight's lint oracles (docs/PORTING-LINT.md).
val lintVersion = "32.6.0-alpha02"

kotlin { jvmToolchain(17) }

dependencies {
    compileOnly("com.android.tools.lint:lint-api:$lintVersion")
}

tasks.jar {
    manifest {
        attributes("Lint-Registry-v2" to "com.example.lint.GradleDepsRegistry")
    }
}
