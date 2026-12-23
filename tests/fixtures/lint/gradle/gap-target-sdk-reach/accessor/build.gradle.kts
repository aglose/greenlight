plugins {
    id("com.android.application")
}

android {
    namespace = "test.accessor"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 31
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation(projects.coreUI)
}
