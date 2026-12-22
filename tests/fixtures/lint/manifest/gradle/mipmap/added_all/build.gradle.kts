plugins {
    id("com.android.application")
}

android {
    namespace = "test.added_all"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations.addAll(listOf("fr", "hdpi"))
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
