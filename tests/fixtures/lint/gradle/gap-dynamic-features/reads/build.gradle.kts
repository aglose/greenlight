// `dynamicFeatures` is read, and stays empty: lint offers `fooImplementation` only.
plugins {
    id("com.android.application")
}

android {
    namespace = "test.reads"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    val none = dynamicFeatures.contains(":feature4")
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
