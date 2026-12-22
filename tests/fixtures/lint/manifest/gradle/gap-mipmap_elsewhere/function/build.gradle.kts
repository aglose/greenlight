plugins {
    id("com.android.application")
}

android {
    namespace = "test.function"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}

android.keepAll()
