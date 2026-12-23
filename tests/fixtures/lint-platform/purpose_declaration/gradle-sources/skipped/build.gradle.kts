plugins {
    id("com.android.application")
}

android {
    namespace = "test.skipped"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 41
    }
    sourceSets["debug"].manifest.srcFile("node_modules/debug/AndroidManifest.xml")
    lint {
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}
