plugins {
    id("com.android.application")
}

android {
    namespace = "test.computed"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        val wanted = listOf("en", "hdpi")
        resourceConfigurations += wanted
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
