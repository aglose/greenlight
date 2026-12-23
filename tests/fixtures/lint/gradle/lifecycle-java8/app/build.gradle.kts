// What names the annotation processor, in a module of Java 8.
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
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    dynamicFeatures += setOf(":feature", ":feature8")
    lint {
        checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
        abortOnError = false
        xmlReport = true
    }
}

val v = "2.8.0"

fun version() = v

val probe by configurations.creating

dependencies {
    annotationProcessor("android.arch.lifecycle:compiler:1.1.1")
    annotationProcessor("androidx.lifecycle:lifecycle-compiler:2.8.0")
    testAnnotationProcessor("androidx.lifecycle:lifecycle-compiler:2.8.0")
    implementation("androidx.lifecycle:lifecycle-compiler:2.8.0")
    "probe"("androidx.lifecycle:lifecycle-compiler:2.8.0")
    probe("androidx.lifecycle:lifecycle-compiler")
    probe("androidx.lifecycle:lifecycle-compiler:$v")
    probe("androidx.lifecycle:lifecycle-compiler:" + v)
    probe("androidx.lifecycle:lifecycle-compiler:${version()}")
    probe("androidx.lifecycle:" + "lifecycle-compiler:2.8.0")
    probe("""androidx.lifecycle:lifecycle-compiler:2.8.0""")
    probe("androidx.lifecycle:lifecycle-compiler-extra:1.0")
    probe("com.example.android.arch.lifecycle:compiler:1.0")
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0@jar")
    probe(platform("androidx.lifecycle:lifecycle-compiler:2.8.0"))
    probe(testFixtures("androidx.lifecycle:lifecycle-compiler:2.8.0"))
    constraints {
        implementation("androidx.lifecycle:lifecycle-compiler:2.8.0")
        probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    }
    @Suppress("X") probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    if (v.isEmpty()) {
        probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    }

    // Nothing lint takes for it.
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0") { isTransitive = false }
    probe(group = "androidx.lifecycle", name = "lifecycle-compiler", version = "2.8.0")
    probe(mapOf("group" to "androidx.lifecycle", "name" to "lifecycle-compiler", "version" to "2.8.0"))
    add("probe", "androidx.lifecycle:lifecycle-compiler:2.8.0")
    probe(libs.lifecycle.compiler)
    probe(files("androidx.lifecycle:lifecycle-compiler"))
    probe("androidx.lifecycle:lifecycle-common-java8:2.8.0")
    probe("androidx.lifecycle:lifecycle-runtime:2.8.0")
    probe("com.example.lifecycle:compiler:1.0")
    //noinspection LifecycleAnnotationProcessorWithJava8
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
