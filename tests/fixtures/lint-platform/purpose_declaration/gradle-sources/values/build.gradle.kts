plugins {
    id("com.android.application")
}

android {
    namespace = "test.values"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 41
    }
    sourceSets["debug"].res.srcDir("node_modules/res")
    lint {
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}
