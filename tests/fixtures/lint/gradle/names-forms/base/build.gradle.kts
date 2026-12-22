// A dynamic feature depends on this application, but the application does not list it as its own.
plugins {
    id("com.android.application")
}

android {
    namespace = "test.base"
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

dependencies {
    fooCompile("com.example:a:1.0")
}
