plugins {
    id("com.android.dynamic-feature")
}

android {
    namespace = "test.both"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation(project(":base"))
    implementation(project(":wearlib"))
}
