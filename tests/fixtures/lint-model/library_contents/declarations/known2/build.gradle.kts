plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "test.known2"
    compileSdk = 37
    defaultConfig { minSdk = 24 }
    lint {
        checkOnly += listOf("Aligned16KB", "GlobalOptionInConsumerRules")
        abortOnError = false
        xmlReport = true
        ignoreTestSources = true
    }
}

dependencies {
    implementation("com.google.ar:core:1.43.0")
    implementation("androidx.datastore:datastore-core-android:1.1.0-beta02")
    implementation("org.chromium.net:cronet-embedded:119.6045.32")
    implementation("com.google.mediapipe:tasks-text:0.10.20")
    implementation("com.google.mlkit:entity-extraction:16.0.0-beta6")
    implementation("com.google.firebase:firebase-crashlytics-ndk:19.0.2")
    implementation("androidx.graphics:graphics-path:1.0.0-rc01")
}
