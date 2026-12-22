plugins {
    id("com.android.library")
}

android {
    namespace = "test.odd"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += listOf("HDPI", "hdpi-v4", "240dpi", " mdpi")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
