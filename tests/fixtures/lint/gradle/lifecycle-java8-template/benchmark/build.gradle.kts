/*
 * Copyright (C) 2026 The Example Open Source Project
 */

plugins {
    alias(libs.plugins.android.test)
}

android {
    namespace = "test.benchmark"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    buildTypes {
        create("benchmark") {
            isDebuggable = true
            signingConfig = getByName("debug").signingConfig
            matchingFallbacks += listOf("release")
        }
    }
    targetProjectPath = ":app"
}

androidComponents {
    beforeVariants(selector().all()) {
        it.enable = it.buildType == "debug"
    }
}

dependencies {
    annotationProcessor("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
