plugins {
    id("com.android.library")
}

android {
    namespace = "test.library_off_feature"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    buildFeatures {
        androidResources = false
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
