plugins {
    id("com.android.library")
}

android {
    namespace = "test.library_off"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    androidResources {
        enable = false
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
