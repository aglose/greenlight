plugins {
    id("com.android.application")
}

android {
    namespace = "test.subs"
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
    rootProject.subprojects.filter { it.name == "wearlib" }.forEach { implementation(it) }
}
