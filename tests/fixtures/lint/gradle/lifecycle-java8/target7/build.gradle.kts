// The class files' version is not the source's.
plugins {
    id("com.android.library")
}

android {
    namespace = "test.target7"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    compileOptions {
        targetCompatibility = JavaVersion.VERSION_1_7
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
