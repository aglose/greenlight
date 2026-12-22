// The plugin that gives a multiplatform library its lint task may come from the catalog.
plugins {
    id("com.android.kotlin.multiplatform.library")
    id("org.jetbrains.kotlin.multiplatform")
    alias(libs.plugins.android.lint)
}

kotlin {
    android {
        namespace = "test.multiplatform"
        compileSdk = 37
        minSdk = 24
    }
}

lint {
    checkOnly += listOf("BomWithoutPlatform", "GradleDeprecatedConfiguration")
    abortOnError = false
    xmlReport = true
}

val fooProvided by configurations.creating

dependencies {
    fooProvided("androidx.compose:compose-bom:1.0")
    fooProvided("com.example:a:1.0")
}
