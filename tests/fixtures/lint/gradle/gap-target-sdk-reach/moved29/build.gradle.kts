plugins {
    id("com.android.application")
}

android {
    namespace = "test.moved29"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    sourceSets.getByName("main").manifest.srcFile("src/alt/AndroidManifest.xml")
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
