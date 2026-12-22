plugins {
    id("com.android.application")
}

android {
    namespace = "test.moved31"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 31
    }
    sourceSets.getByName("main").manifest.srcFile("src/alt/Wear.xml")
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
