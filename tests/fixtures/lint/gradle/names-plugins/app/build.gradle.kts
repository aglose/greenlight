// An application that names its dynamic feature in a call.
plugins {
    id("com.android.application")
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

android.dynamicFeatures.add(":feature")

val fooCompile by configurations.creating
val fooProvided by configurations.creating

dependencies {
    fooProvided("androidx.compose:compose-bom:1.0")
    fooCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
}
