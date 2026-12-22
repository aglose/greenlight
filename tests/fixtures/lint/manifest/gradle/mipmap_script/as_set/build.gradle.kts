plugins {
    id("com.android.application")
}

android {
    namespace = "test.as_set"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resConfigs(setOf("en", "hdpi"))
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
