plugins {
    id("com.android.application")
}

android {
    namespace = "test.srcset"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 33
    }
    sourceSets.getByName("main").manifest.srcFile("AndroidManifest.xml")
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
