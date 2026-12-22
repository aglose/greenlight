// An application with a dynamic feature: another module can consume its `api`.
plugins {
    id("com.android.application")
}

android {
    namespace = "test.base"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    dynamicFeatures += setOf(":feature")
    lint {
        checkOnly += listOf("GradleDeprecatedConfiguration")
        abortOnError = false
        xmlReport = true
    }
}

val fooCompile by configurations.creating
val testFooCompile by configurations.creating
val fooProvided by configurations.creating

dependencies {
    fooCompile("com.example:a:1.0")
    testFooCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
}
