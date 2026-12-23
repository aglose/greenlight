plugins {
    id("com.android.application")
}

android {
    namespace = "test.cond29"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    if (providers.gradleProperty("wear").isPresent) {
        implementation(project(":wearlib"))
    }
}
