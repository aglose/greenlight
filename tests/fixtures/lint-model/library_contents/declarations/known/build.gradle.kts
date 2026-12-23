plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "test.known"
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
    implementation("com.google.ar:core:1.42.0")
    implementation("androidx.datastore:datastore-core-android:1.1.0-beta01")
    implementation("org.chromium.net:cronet-embedded:119.6045.31")
    implementation("com.google.mediapipe:tasks-text:0.20230731")
    implementation("com.google.mlkit:entity-extraction:16.0.0-beta5")
    implementation("com.google.firebase:firebase-crashlytics-ndk:19.0.1")
    implementation("androidx.graphics:graphics-path:1.0.0-alpha02")
    implementation("com.google.fake:fake:1.0")
    implementation("androidx.fake:fake:1.0")
    implementation("com.android.fake:fake:1.0")
    implementation("com.crashlytics.fake:fake:1.0")
    implementation("org.chromium.net:fake:1.0")
    implementation("com.googlefake:fake:1.0")
    implementation("com.google.android.fhir:engine:1.0")
    implementation("com.google.android.fhir:other:1.0")
}
