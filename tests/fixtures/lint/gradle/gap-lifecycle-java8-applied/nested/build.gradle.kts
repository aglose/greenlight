// A script that a script applies sets the level.
plugins {
    id("com.android.library")
}

android {
    namespace = "test.nested"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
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

apply(from = "levels.gradle.kts")
