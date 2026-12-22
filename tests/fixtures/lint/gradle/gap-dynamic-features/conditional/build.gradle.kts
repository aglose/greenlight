// `dynamicFeatures` stays empty: lint offers `fooImplementation` only.
plugins {
    id("com.android.application")
}

android {
    namespace = "test.conditional"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    if (providers.gradleProperty("withFeature").isPresent) {
        dynamicFeatures += ":feature3"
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
