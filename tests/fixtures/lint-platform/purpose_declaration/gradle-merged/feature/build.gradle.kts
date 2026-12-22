plugins {
    id("com.android.dynamic-feature")
}

android {
    namespace = "test.feature"
    compileSdk = 37
    defaultConfig {
        minSdk = 30
    }
    lint {
        checkOnly += "MissingPurpose"
        checkOnly += "InvalidPurposeString"
        abortOnError = false
        xmlReport = true
    }
}

dependencies {
    implementation(project(":base"))
}
