plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("com.android.lint")
}

lint {
    checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
    abortOnError = false
    xmlReport = true
}

kotlin {
    jvm()
    sourceSets {
        commonMain.dependencies {
            implementation("androidx.lifecycle:lifecycle-compiler:2.8.0")
        }
    }
}

val probe by configurations.creating

dependencies {
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
