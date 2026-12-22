plugins {
    id("com.android.application")
}

android {
    namespace = "test.flavorset2"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
        targetSdk = 29
    }
    flavorDimensions += "kind"
    productFlavors {
        create("watch") { dimension = "kind" }
        create("big") { dimension = "kind" }
    }
    lint {
        checkOnly += listOf("ExpiredTargetSdkVersion", "ExpiringTargetSdkVersion", "OldTargetApi")
        abortOnError = false
        xmlReport = true
    }
}
