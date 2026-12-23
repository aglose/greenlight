// A script the module applies sets Java 7.
plugins {
    id("com.android.library")
}

android {
    namespace = "test.applied"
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

apply(from = "../levels.gradle")
