plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
    id("acme.detekt")
}

android {
    compileSdk = 36
    defaultConfig {
        minSdk = 26
    }
    lint {
        warningsAsErrors = true
        checkDependencies = true
    }
}
