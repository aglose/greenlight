// A coordinate that needs evaluating, and a level that does.
plugins {
    id("com.android.application")
}

android {
    namespace = "test.app"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
    }
    lint {
        checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
        abortOnError = false
        xmlReport = true
    }
}

val group1 = "androidx.lifecycle"
val artifact = "lifecycle-compiler"
val whole = "androidx.lifecycle:lifecycle-compiler:2.8.0"

val probe by configurations.creating

dependencies {
    probe("$group1:lifecycle-compiler:2.8.0")
    probe("androidx.lifecycle:$artifact:2.8.0")
    probe("androidx.lifecycle:" + artifact + ":2.8.0")
    probe("androidx.lifecycle\u003alifecycle-compiler:2.8.0")
    probe(whole)
    probe("$whole")
    probe(("androidx.lifecycle:lifecycle-compiler:2.8.0"))
}
