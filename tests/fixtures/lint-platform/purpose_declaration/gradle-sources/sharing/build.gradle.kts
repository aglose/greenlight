plugins {
    id("com.android.application")
}

android {
    namespace = "test.sharing"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
        targetSdk = 41
    }
    sourceSets["debug"].manifest.srcFile("../common/Debug.xml")
    lint {
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}
