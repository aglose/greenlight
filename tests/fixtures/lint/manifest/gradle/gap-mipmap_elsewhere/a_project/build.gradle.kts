plugins {
    id("com.android.application")
}

android {
    namespace = "test.a_project"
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

project(":by_project") {
    plugins.withId("com.android.application") {
        extensions.configure<com.android.build.api.variant.ApplicationAndroidComponentsExtension> {
            finalizeDsl { it.defaultConfig.resourceConfigurations.clear() }
        }
    }
}
