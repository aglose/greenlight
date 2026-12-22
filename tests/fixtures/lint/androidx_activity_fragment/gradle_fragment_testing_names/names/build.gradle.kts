plugins {
    id("com.android.library")
}

android {
    namespace = "test.names"
    compileSdk = 37
    defaultConfig {
        minSdk = 24
    }
    lint {
        checkOnly += "FragmentGradleConfiguration"
        disable += setOf("ObsoleteLintCustomCheck", "UnknownIssueId")
        abortOnError = false
        xmlReport = true
    }
}

class Fake {
    var dep: Any = ""
    var implementation: Any = ""
    val a: Fake? get() = this
    val self: Fake get() = this
    fun implementation(s: Any?): Fake = this
    fun <T> api(s: T): Fake = this
    fun debugImplementation(s: Any): Fake = this
    fun dependencies(b: Fake.() -> Unit) {}
    val implementationOf: (Any) -> Unit = {}
    operator fun set(k: Any, v: Any) {}
    operator fun get(k: Any): Any = k
    infix fun compileOnly(s: Any): Fake = this
}
class Implementation(val s: Any)
class ApiDep(val s: Any) { operator fun invoke(s: Any) {} }
fun fake(b: Fake.() -> Unit) {}
fun anything(b: Any?) {}

val shapeImplementation: (String) -> Unit = {}
val shapeApi = ApiDep(1)
fake {
    Implementation("androidx.fragment:fragment-testing:1.9.2")
    implementationOf("androidx.fragment:fragment-testing:1.9.2")
    shapeImplementation("androidx.fragment:fragment-testing:1.9.2")
    shapeApi("androidx.fragment:fragment-testing:1.9.2")
    self.implementationOf("androidx.fragment:fragment-testing:1.9.2")
    implementationOf.invoke("androidx.fragment:fragment-testing:1.9.2")
    api<String>("androidx.fragment:fragment-testing:1.9.2")
    api<Any>("androidx.fragment:fragment-testing:1.9.2").api<Any>("androidx.fragment:fragment-testing:1.9.2")
    this compileOnly "androidx.fragment:fragment-testing:1.9.2"
    this@fake.implementation("androidx.fragment:fragment-testing:1.9.2")
    a?.implementation("androidx.fragment:fragment-testing:1.9.2")
    a
        ?.implementation("androidx.fragment:fragment-testing:1.9.2")
    self
        .self
        .implementation("androidx.fragment:fragment-testing:1.9.2")
    a!!.implementation("androidx.fragment:fragment-testing:1.9.2")
    File("androidx.fragment:fragment-testing:1.9.2")
    StringBuilder("androidx.fragment:fragment-testing:1.9.2")
    `implementation` ("androidx.fragment:fragment-testing:1.9.2")
    implementation ( "androidx.fragment:fragment-testing:1.9.2" )
    implementation("androidx.fragment:fragment-testing:1.9.2"!!)
    implementation("androidx.fragment:fragment-testing:1.9.2".toString())
    implementation("androidx.fragment:fragment-testing:1.9.2" to "x")
    implementation("androidx.fragment:fragment-testing:1.9.2" to "androidx.fragment:fragment-testing:1.9.2")
    implementation("androidx.fragment:fragment-testing:1.9.2" as String)
    implementation("androidx.fragment:fragment-testing:1.9.2" as? String ?: "x")
    implementation(if (true) "androidx.fragment:fragment-testing:1.9.2" else "")
    implementation($$"androidx.fragment:fragment-testing:1.9.2")
    implementation("androidx.fragment:fragment-testing:1.9.2"[0])
    implementation(lab@ "androidx.fragment:fragment-testing:1.9.2")
    this["implementation"] = "androidx.fragment:fragment-testing:1.9.2"
    self["implementation"] = "androidx.fragment:fragment-testing:1.9.2"
    self.self["implementation"] = "androidx.fragment:fragment-testing:1.9.2"
    dep = ("androidx.fragment:fragment-testing:1.9.2")
    self.dep = implementation("androidx.fragment:fragment-testing:1.9.2")
    a?.dep = "androidx.fragment:fragment-testing:1.9.2"
}
listOf("androidx.fragment:fragment-testing:1.9.2").forEach { Implementation(it) }
listOf(1).map { Implementation("androidx.fragment:fragment-testing:1.9.2") }
listOf(1).map { Regex("androidx.fragment:fragment-testing:1.9.2") }
extra["implementation"] = "androidx.fragment:fragment-testing:1.9.2"
extra.set("implementation", "androidx.fragment:fragment-testing:1.9.2")
extra.apply { set("implementation", "androidx.fragment:fragment-testing:1.9.2") }

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
}
