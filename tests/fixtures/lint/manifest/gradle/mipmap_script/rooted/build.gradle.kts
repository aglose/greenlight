plugins {
    id("com.android.application")
}

android {
    namespace = "test.rooted"
    compileSdk = 35
    defaultConfig {
        minSdk = 24
        resourceConfigurations += "hdpi"
    }
    sourceSets {
        getByName("main").setRoot("other")
    }
    lint {
        checkOnly += "MipmapIcons"
        abortOnError = false
        xmlReport = true
    }
}
