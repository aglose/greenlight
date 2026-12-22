plugins {
    id("test.application")
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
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
