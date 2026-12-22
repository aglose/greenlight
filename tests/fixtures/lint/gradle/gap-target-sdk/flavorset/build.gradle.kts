plugins {
    id("com.android.application")
}

android {
    namespace = "test.flavorset"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    flavorDimensions += "kind"
    productFlavors {
        create("watch") { dimension = "kind" }
        create("phone") { dimension = "kind" }
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
