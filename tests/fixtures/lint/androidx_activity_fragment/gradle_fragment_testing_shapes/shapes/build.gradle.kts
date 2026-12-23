plugins {
    id("com.android.library")
}

android {
    namespace = "test.shapes"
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
    val a: Fake get() = this
    fun implementation(s: Any): Fake = this
    fun implementation(s: String, t: String) {}
    fun implementation(s: Any, b: Fake.() -> Unit) {}
    fun debugImplementation(s: Any) {}
    fun platform(s: Any): Any = s
    fun exclude(s: String) {}
    fun add(c: String, s: Any) {}
    fun dependencies(b: Fake.() -> Unit) {}
    fun constraints(b: Fake.() -> Unit) {}
    operator fun String.invoke(s: String) {}
}
fun fake(b: Fake.() -> Unit) {}
fun config(s: String): String = s

val coordinate = "androidx.fragment:fragment-testing:1.9.2"
val v = "1.9.2"

fake {
    // How the coordinate is written.
    dependencies {
        implementation("androidx.fragment:fragment-testing:$v")
        implementation("androidx.fragment:fragment-testing:${config("x")}")
        implementation("androidx.fragment:fragment-testing:" + v)
        implementation("androidx.fragment:fragment-testing:" + "1.9.2")
        implementation("androidx.fragment:fragment-testing" + ":" + v + "")
        implementation("""androidx.fragment:fragment-testing:1.9.2""")
        implementation(("androidx.fragment:fragment-testing:1.9.2"))
        implementation("androidx.fragment:fragment-testing")
        implementation("androidx.fragment:fragment-testing-ktx:1.0")
        implementation("androidx.fragment:fragment-testinger")
        implementation(" androidx.fragment:fragment-testing:1.0")
        implementation("androidx.fragment:fragment-ktx:1.9.2")
        implementation(coordinate)
        implementation(platform("androidx.fragment:fragment-testing:1.9.2"))
        implementation(/* c */ "androidx.fragment:fragment-testing:1.9.2" /* d */)
        implementation(
            "androidx.fragment:fragment-testing:1.9.2",
        )
        implementation("")
        implementation("L")
    }
    // How the call is written.
    dependencies {
        implementation("androidx.fragment:fragment-testing:1.9.2") { dep = "" }
        implementation("androidx.fragment:fragment-testing:1.9.2") { dep = "androidx.fragment:fragment-testing:1.9.2" }
        implementation("androidx.fragment:fragment-testing", "1.9.2")
        implementation(s = "androidx.fragment:fragment-testing:1.9.2")
        add("implementation", "androidx.fragment:fragment-testing:1.9.2")
        "implementation"("androidx.fragment:fragment-testing:1.9.2")
        "debugImplementation"("androidx.fragment:fragment-testing:1.9.2")
        `implementation`("androidx.fragment:fragment-testing:1.9.2")
        `debugImplementation`("androidx.fragment:fragment-testing:1.9.2")
        this.implementation("androidx.fragment:fragment-testing:1.9.2")
        a.implementation("androidx.fragment:fragment-testing:1.9.2")
        implementation("androidx.fragment:fragment-testing:1.9.2").dep
        implementation("androidx.fragment:fragment-testing:1.9.2").implementation("androidx.fragment:fragment-testing:1.9.2")
        exclude("androidx.fragment:fragment-testing")
        debugImplementation("androidx.fragment:fragment-testing:1.9.2")
        implementation("androidx.fragment:fragment-testing:1.9.2") to 1
        implementation("androidx.fragment:fragment-testing:1.9.2") as Any
        lab@ implementation("androidx.fragment:fragment-testing:1.9.2")
        (implementation("androidx.fragment:fragment-testing:1.9.2"))
        implementation(implementation("androidx.fragment:fragment-testing:1.9.2"))
    }
    // Where the call is.
    dependencies {
        constraints { implementation("androidx.fragment:fragment-testing:1.9.2") }
        if (v == "x") implementation("androidx.fragment:fragment-testing:1.9.2")
        if (v == "x") {
            implementation("androidx.fragment:fragment-testing:1.9.2")
        }
        when (v) {
            "x" -> implementation("androidx.fragment:fragment-testing:1.9.2")
            else -> { implementation("androidx.fragment:fragment-testing:1.9.2") }
        }
        for (i in 1..2) { implementation("androidx.fragment:fragment-testing:1.9.2") }
        listOf(1).forEach { implementation("androidx.fragment:fragment-testing:1.9.2") }
        listOf(1).forEach { i -> implementation("androidx.fragment:fragment-testing:1.9.2") }
        listOf(1).forEach({ implementation("androidx.fragment:fragment-testing:1.9.2") })
        val r = implementation("androidx.fragment:fragment-testing:1.9.2")
        val l: Fake.() -> Unit = { implementation("androidx.fragment:fragment-testing:1.9.2") }
        fun local() { implementation("androidx.fragment:fragment-testing:1.9.2") }
    }
    implementation("androidx.fragment:fragment-testing:1.9.2")
    // Assignments, wherever they are.
    dep = "androidx.fragment:fragment-testing:1.9.2"
    a.dep = "androidx.fragment:fragment-testing:1.9.2"
    this.a.dep = "androidx.fragment:fragment-testing:1.9.2"
    if (v == "x") dep = "androidx.fragment:fragment-testing:1.9.2"
    dep = config("androidx.fragment:fragment-testing:1.9.2")
}
class Holder(var x: String = "androidx.fragment:fragment-testing:1.9.2") {
    var y = "androidx.fragment:fragment-testing:1.9.2"
    fun set() {
        x = "androidx.fragment:fragment-testing:1.9.2"
        this.y += "androidx.fragment:fragment-testing:1.9.2"
    }
}
var debugImplementation: Any = 1
debugImplementation = "androidx.fragment:fragment-testing:1.9.2"
fake { debugImplementation = "androidx.fragment:fragment-testing:1.9.2" }
fun top(b: Fake) {
    b.implementation("androidx.fragment:fragment-testing:1.9.2")
    with(b) { implementation("androidx.fragment:fragment-testing:1.9.2") }
}
// Suppressed, or not.
fake {
    dependencies {
        @Suppress("FragmentGradleConfiguration") implementation("androidx.fragment:fragment-testing:1.9.2")
        @Suppress("unused") implementation("androidx.fragment:fragment-testing:1.9.2")
        //noinspection FragmentGradleConfiguration
        implementation("androidx.fragment:fragment-testing:1.9.2")
        // noinspection FragmentGradleConfiguration
        implementation("androidx.fragment:fragment-testing:1.9.2")
        // noinspection HardcodedText
        implementation("androidx.fragment:fragment-testing:1.9.2")
        implementation("androidx.fragment:fragment-testing:1.9.2") // noinspection FragmentGradleConfiguration
        implementation("androidx.fragment:fragment-testing:1.9.2")
        /* noinspection FragmentGradleConfiguration */
        implementation("androidx.fragment:fragment-testing:1.9.2")
    }
    //noinspection FragmentGradleConfiguration
    dependencies {
        implementation("androidx.fragment:fragment-testing:1.9.2")
    }
}
@Suppress("FragmentGradleConfiguration")
fun suppressed(b: Fake) {
    with(b) { implementation("androidx.fragment:fragment-testing:1.9.2") }
}

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
}
