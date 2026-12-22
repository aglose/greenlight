// A script it applies sets `dynamicFeatures`: lint offers `fooApi` too.
plugins {
    id("com.android.application")
}

android {
    namespace = "test.applied"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("GradleDeprecatedConfiguration")
        abortOnError = false
        xmlReport = true
    }
}

val fooCompile by configurations.creating
val fooProvided by configurations.creating

dependencies {
    fooCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
}

apply(from = "features.gradle")
