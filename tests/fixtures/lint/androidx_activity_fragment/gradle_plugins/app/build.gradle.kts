plugins {
    id("com.android.application")
    id("com.google.firebase.crashlytics") version "3.0.8"
    id("com.google.firebase.firebase-perf") version "2.0.2"
    id("com.google.android.gms.oss-licenses-plugin") version "0.13.0"
    id("com.github.triplet.play") version "4.1.2"
    id("io.sentry.android.gradle") version "6.29.0"
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "FragmentGradleConfiguration"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
