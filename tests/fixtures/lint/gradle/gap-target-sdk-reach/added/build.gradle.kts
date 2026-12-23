plugins {
    id("com.android.application")
}

android {
    namespace = "test.added"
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

androidComponents {
    onVariants { it.sources.manifests.addStaticManifestFile("extra.xml") }
}
