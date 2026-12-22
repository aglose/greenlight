plugins {
    id("com.android.library")
}

android {
    namespace = "test.order_do_while"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "MissingKeepAnnotationPlugin"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

class Fake {
    var dep: Any = ""
    val self: Fake get() = this
    fun implementation(s: Any?): Fake = this
    fun dependencies(b: Fake.() -> Unit): Fake = this
    val run2: (Any) -> Unit = {}
    fun add(s: Any): Boolean = true
    operator fun set(k: Any, v: Any) {}
}
fun fake(b: Fake.() -> Unit): Int = 1
fun <T> any(vararg b: T): Int = 1
if (version == "never") {
    do { fake { dependencies { implementation("androidx.annotation.keep:keep:1.0.0-alpha01") } } }
    while (fake { dependencies { implementation("androidx.annotation.keep:keep:1.0.0-alpha01") } } == 2)
}

dependencies {
    implementation("androidx.annotation.keep:keep:1.0.0-alpha01")
}
