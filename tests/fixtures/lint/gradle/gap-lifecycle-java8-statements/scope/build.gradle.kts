// A scope function: to greenlight it may apply a script.
plugins {
    id("com.android.library")
}

android {
    namespace = "test.scope"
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
dependencies.apply { implementation("androidx.lifecycle:lifecycle-compiler:2.8.0") }
