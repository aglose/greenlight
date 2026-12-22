// A test-only module has no lint task: `targetProjectPath` tells.
plugins {
    id("test.benchmark")
}

android {
    namespace = "test.benchmark"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    targetProjectPath = ":app"
    lint {
        checkOnly += listOf("BomWithoutPlatform", "GradleDeprecatedConfiguration")
        abortOnError = false
        xmlReport = true
    }
}

val fooProvided by configurations.creating

dependencies {
    fooProvided("androidx.compose:compose-bom:1.0")
    fooProvided("com.example:a:1.0")
}
