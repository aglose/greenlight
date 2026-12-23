plugins {
    id("com.android.library")
}

android {
    namespace = "test.setter"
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

val target = project(":valproj")
target.afterEvaluate {
    extensions.configure<com.android.build.api.dsl.LibraryExtension>("android") {
        compileOptions.sourceCompatibility = JavaVersion.VERSION_1_7
    }
}
with(project(":withproj")) {
    afterEvaluate {
        extensions.configure<com.android.build.api.dsl.LibraryExtension>("android") {
            compileOptions.sourceCompatibility = JavaVersion.VERSION_1_7
        }
    }
}
listOf(project(":listed")).forEach {
    it.afterEvaluate {
        extensions.configure<com.android.build.api.dsl.LibraryExtension>("android") {
            compileOptions.sourceCompatibility = JavaVersion.VERSION_1_7
        }
    }
}
