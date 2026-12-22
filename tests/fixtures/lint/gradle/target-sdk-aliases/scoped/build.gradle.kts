plugins {
    id("com.android.application")
}

android {
    namespace = "test.scoped"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 31
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    with(libs) { implementation(horologist.layout) }
}
