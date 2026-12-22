plugins {
    id("com.android.application")
}

android {
    namespace = "test.one"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "xhdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
