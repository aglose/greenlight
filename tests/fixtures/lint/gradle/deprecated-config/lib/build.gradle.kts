// A library.
plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "test.lib"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += listOf("GradleDeprecatedConfiguration")
        abortOnError = false
        xmlReport = true
    }
}

val fooCompile by configurations.creating
val testFooCompile by configurations.creating
val fooProvided by configurations.creating

dependencies {
    fooCompile("com.example:a:1.0")
    testFooCompile("com.example:a:1.0")
    fooProvided("com.example:a:1.0")
}

val barCompile by configurations.creating
val androidTestBarCompile by configurations.creating
val fooCompileCompile by configurations.creating

dependencies {
    barCompile("com.example:a:1.0")
    androidTestBarCompile("com.example:a:1.0")
    fooCompileCompile("com.example:a:1.0")
}

class Fake {
    fun compile(s: Any) {}
    fun Compile(s: Any) {}
    fun testCompile(s: Any) {}
    fun dependencies(b: Fake.() -> Unit) {}
}
Fake().dependencies {
    compile("com.example:a:1.0")
    Compile("com.example:a:1.0")
    testCompile("com.example:a:1.0")
}
