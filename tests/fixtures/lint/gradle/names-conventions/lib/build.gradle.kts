plugins {
    id("test.library")
}

android {
    namespace = "test.lib"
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
