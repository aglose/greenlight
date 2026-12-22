plugins {
    id("com.android.library")
}

android {
    namespace = "test.forms1"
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
val v = "2.8.0"
val one = "androidx.lifecycle:lifecycle-compiler:2.8.0"
fun DependencyHandler.own(s: String) = add("probe", s)
fun implementation2(s: String, t: String = "") = s
class Holder { fun probe(s: String) = s; fun dependencies(f: Holder.() -> Unit) = f() }

dependencies {
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0".toString())
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0".trim())
    probe("x:y:1".replace("x:y", "androidx.lifecycle:lifecycle-compiler"))
    own("androidx.lifecycle:lifecycle-compiler:2.8.0")
    own(s = "androidx.lifecycle:lifecycle-compiler:2.8.0")
    probe(create("androidx.lifecycle:lifecycle-compiler:2.8.0"))
    println("androidx.lifecycle:lifecycle-compiler:2.8.0")
    println("Uses androidx.lifecycle:lifecycle-compiler and more")
    implementation2("androidx.lifecycle:lifecycle-compiler:2.8.0", "x")
    implementation2("x", "androidx.lifecycle:lifecycle-compiler:2.8.0")
    listOf("androidx.lifecycle:lifecycle-compiler:2.8.0").forEach { probe(it) }
    listOf("a").forEach { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    listOf("a").forEach { implementation("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    run { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    run { implementation("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    this.implementation("androidx.lifecycle:lifecycle-compiler:2.8.0")
    this.own("androidx.lifecycle:lifecycle-compiler:2.8.0")
    dependencies.implementation("androidx.lifecycle:lifecycle-compiler:2.8.0")
    fun local() {
        probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    }
    local()
    val x = probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    if (v == "1") probe("androidx.lifecycle:lifecycle-compiler:2.8.0") else probe("androidx.lifecycle:lifecycle-compiler:2.9.0")
    when (v) { "1" -> probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    try { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } finally { }
    for (i in 1..1) probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    implementation("androidx.annotation:annotation:1.8.0") { exclude("androidx.lifecycle:lifecycle-compiler", "x") }
    implementation("androidx.annotation:annotation:1.8.0") { because("androidx.lifecycle:lifecycle-compiler") }
    modules { module("androidx.lifecycle:lifecycle-compiler") { } }
    components { withModule("androidx.lifecycle:lifecycle-compiler") { } }
    probe("ANDROIDX.lifecycle:lifecycle-compiler:2.8.0")
    probe("androidx.lifecycle:lifecycle-compiler\t:2.8.0")
    probe("androidx.lifecycle:lifecycle-compiler:${one.substringAfterLast(":")}")
    probe("androidx.lifecycle:lifecycle-compiler:" + (v + ""))
    probe("androidx.lifecycle:lifecycle-compiler:" + if (v == "1") "1" else "2.8.0")
    probe(platform("androidx.lifecycle:lifecycle-compiler:2.8.0") as Any)
    probe(enforcedPlatform("androidx.lifecycle:lifecycle-compiler:2.8.0"))
    probe(platform("androidx.lifecycle:" + "lifecycle-compiler:2.8.0"))
    probe(platform("androidx.lifecycle:lifecycle-compiler:2.8.0") { })
    @Suppress("LifecycleAnnotationProcessorWithJava8") probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0"); probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    // probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    /* probe("androidx.lifecycle:lifecycle-compiler:2.8.0") */
}

Holder().dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
afterEvaluate { dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
configurations.configureEach { resolutionStrategy { force("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
buildscript { dependencies { classpath("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
