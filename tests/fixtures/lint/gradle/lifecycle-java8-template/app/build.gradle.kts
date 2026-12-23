/*
 * Copyright (C) 2026 The Example Open Source Project
 */

plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "test.app"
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
    // Project dependencies
    implementation(project(":lib"))
    annotationProcessor("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
