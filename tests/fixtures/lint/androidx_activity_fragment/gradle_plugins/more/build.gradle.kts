plugins {
    id("com.android.library")
    id("io.gitlab.arturbosch.detekt") version "1.23.8"
    id("androidx.navigation.safeargs") version "2.10.2"
    id("androidx.baselineprofile") version "1.5.0"
    id("com.google.protobuf") version "0.10.1"
    id("io.github.takahirom.roborazzi") version "1.82.0"
}

android {
    namespace = "test.more"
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
