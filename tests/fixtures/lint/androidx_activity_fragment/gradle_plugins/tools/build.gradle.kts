plugins {
    id("com.android.library")
    id("dev.detekt") version "2.0.0-alpha.8"
    id("org.jlleitschuh.gradle.ktlint") version "15.0.1"
    id("com.diffplug.spotless") version "8.12.0"
    id("com.github.ben-manes.versions") version "0.67.0"
    id("com.autonomousapps.dependency-analysis") version "3.21.0"
    id("app.cash.licensee") version "1.14.1"
    id("com.vanniktech.maven.publish") version "0.37.0"
}

android {
    namespace = "test.tools"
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
