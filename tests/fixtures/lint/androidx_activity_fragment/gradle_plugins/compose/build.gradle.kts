plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21"
    id("app.cash.paparazzi") version "2.0.0-alpha06"
    id("com.mikepenz.aboutlibraries.plugin") version "15.4.0-rc01"
}

android {
    namespace = "test.compose"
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
    implementation("androidx.compose.runtime:runtime:1.10.0")
}

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing:1.9.2")
    androidTestImplementation("androidx.fragment:fragment-testing-manifest:1.9.2")
}
