plugins {
    id("com.android.application")
}

android {
    namespace = "test.app"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += listOf("en", "hdpi")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
