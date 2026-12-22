plugins {
    id("com.android.application")
}

android {
    namespace = "test.receiver"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
    }
    defaultConfig.resourceConfigurations += "hdpi"
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
