// The build's own `JavaVersion`.
plugins {
    id("com.android.library")
}

object JavaVersion {
    val VERSION_17 = org.gradle.api.JavaVersion.VERSION_1_7
}

android {
    namespace = "test.shadow"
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
