plugins {
    id("com.android.library")
}

android {
    namespace = "test.variable7"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    val level = JavaVersion.VERSION_1_7
    compileOptions {
        sourceCompatibility = level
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
