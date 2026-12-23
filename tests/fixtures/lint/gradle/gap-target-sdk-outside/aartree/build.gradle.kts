plugins {
    id("com.android.application")
}

android {
    namespace = "test.aartree"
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
    implementation(fileTree("../aarfile/libs") { include("*.aar") })
}
