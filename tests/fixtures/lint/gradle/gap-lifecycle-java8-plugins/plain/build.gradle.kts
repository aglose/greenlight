// The same, in a module that states no level.
plugins {
    id("com.android.library")
    id(libs.plugins.test.library.get().pluginId)
}

android {
    namespace = "test.plain"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
        abortOnError = false
        xmlReport = true
    }
}

val probe by configurations.creating

dependencies {
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
