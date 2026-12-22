plugins {
    id("com.android.application")
}

android {
    namespace = "test.test_type"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    buildTypes {
        create("staging") {}
    }
    testBuildType = "staging"
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
