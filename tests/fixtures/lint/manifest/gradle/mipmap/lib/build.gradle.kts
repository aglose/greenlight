plugins {
    id("com.android.library")
}

android {
    namespace = "test.lib"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "xxhdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
