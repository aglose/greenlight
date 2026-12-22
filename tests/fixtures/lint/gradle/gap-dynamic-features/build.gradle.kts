plugins {
    alias(libs.plugins.android.application) apply false
}

project(":configured") {
    plugins.withId("com.android.application") {
        extensions.configure<com.android.build.api.dsl.ApplicationExtension>("android") {
            dynamicFeatures += ":feature2"
        }
    }
}
