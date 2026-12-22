plugins {
    id("com.android.application")
}

android {
    namespace = "test.script"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}

apply(from = "../config/android/all.gradle")
