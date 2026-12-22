// An application with a plugin greenlight does not know: it may set `dynamicFeatures`.
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlinx.kover")
}

android {
    namespace = "test.app"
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
