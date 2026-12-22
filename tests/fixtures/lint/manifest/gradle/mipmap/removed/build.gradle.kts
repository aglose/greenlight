plugins {
    id("com.android.application")
}

android {
    namespace = "test.removed"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += listOf("en", "hdpi")
        resourceConfigurations -= "hdpi"
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
