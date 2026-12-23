plugins {
    id("com.android.library")
}

android {
    namespace = "test.branch"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    compileOptions {
        if (project.hasProperty("old")) {
            sourceCompatibility = JavaVersion.VERSION_1_7
        }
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
