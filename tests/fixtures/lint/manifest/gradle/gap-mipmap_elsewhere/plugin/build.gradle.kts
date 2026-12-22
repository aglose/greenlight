plugins {
    id("com.android.application")
    id("acme.all")
}

android {
    namespace = "test.plugin"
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
