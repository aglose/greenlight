plugins {
    id("com.android.application")
}

android {
    namespace = "test.added"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations.add("xxxhdpi")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
