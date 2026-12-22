plugins {
    id("com.android.application")
}

androidComponents {
    beforeVariants(selector().withBuildType("debug")) { it.enable = false }
}

android {
    namespace = "test.no_debug"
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
