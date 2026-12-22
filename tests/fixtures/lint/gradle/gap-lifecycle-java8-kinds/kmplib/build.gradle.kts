plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("com.android.kotlin.multiplatform.library")
    id("com.android.lint")
}

lint {
    checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
    abortOnError = false
    xmlReport = true
}

kotlin {
    android {
        namespace = "test.kmplib"
        compileSdk = 37
        minSdk = 24
    }
}

val probe by configurations.creating

dependencies {
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
