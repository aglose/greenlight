plugins {
    id("com.android.application")
}

android {
    namespace = "test.mixed"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        val more = "en"
        resourceConfigurations += listOf(more, "hdpi")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
