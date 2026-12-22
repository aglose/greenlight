plugins {
    id("java-library")
    id("com.android.lint")
}

lint {
    checkOnly += listOf("LifecycleAnnotationProcessorWithJava8")
    abortOnError = false
    xmlReport = true
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
}
tasks.withType<JavaCompile>().configureEach {
    options.release = 7
}

val probe by configurations.creating

dependencies {
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
