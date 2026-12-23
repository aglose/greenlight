plugins {
    alias(libs.plugins.android.application)
    id("org.jetbrains.kotlin.android")
    id("acme.detekt")
}

android {
    namespace = "com.acme.app"
    compileSdk = 36
    defaultConfig {
        applicationId = "com.acme.app"
        minSdk = 26
        targetSdk = 36
    }
}

dependencies {
    implementation(projects.core.common)
    implementation(projects.core.network)
    implementation(projects.feature.home)
}
