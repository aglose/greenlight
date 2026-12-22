plugins {
    id("com.android.application")
}

android {
    namespace = "test.phonedata"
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
    implementation(libs.phone.data) { isTransitive = false }
}
