plugins {
    id("com.android.application")
}

android {
    namespace = "test.default_type"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    buildTypes {
        create("staging") {
            isDefault = true
        }
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
