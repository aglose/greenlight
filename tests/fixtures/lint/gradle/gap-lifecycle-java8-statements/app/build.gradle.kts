plugins {
    id("com.android.library")
}

android {
    namespace = "test.app"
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
val other = "x"
class Foo { var bar: Any = "" }
fun <T> kotlin(f: () -> T) = f()

fun never() {
var foo: Any = Foo()
val fooo = Foo()
fun <T> gen(s: String) = s
dependencies {
    constraints {
        probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
        implementation("androidx.lifecycle:lifecycle-compiler:2.8.0")
        implementation("androidx.lifecycle:lifecycle-compiler:2.8.0") { because("x") }
    }
    add("probe", "androidx.lifecycle:lifecycle-compiler:2.8.0")
    add("androidx.lifecycle:lifecycle-compiler:2.8.0", "x") as? Any
    "probe"("androidx.lifecycle:lifecycle-compiler:2.8.0")
    probe("androidx.lifecycle", "lifecycle-compiler", "2.8.0")
    probe(group = "androidx.lifecycle", name = "lifecycle-compiler", version = "2.8.0")
    probe("androidx.lifecycle:lifecycle-compiler") { isTransitive = false }
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0", { isTransitive = false })
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0" as Any)
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0"!!)
    probe(("androidx.lifecycle:lifecycle-compiler:2.8.0"))
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0" to 1)
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0" ?: "x")
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0"[0])
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0" == other)
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0" + 1)
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0".also { println(it) })
    probe("x:y:1".also { println("androidx.lifecycle:lifecycle-compiler") })
    probe("x:y:1" + { "androidx.lifecycle:lifecycle-compiler" }())
    probe("x:y:1" + listOf("androidx.lifecycle:lifecycle-compiler").size)
    probe("androidx.lifecycle:" + "lifecycle-compiler" + ":2.8.0")
    probe("androidx.lifecycle:" + ("lifecycle-compiler" + ":2.8.0"))
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0" /* c */ + "")
    probe(platform(notation = "androidx.lifecycle:lifecycle-compiler:2.8.0"))
    probe(platform("androidx.lifecycle:lifecycle-compiler:2.8.0",))
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0",)
    probe(testFixtures("androidx.lifecycle:lifecycle-compiler:2.8.0"))
    probe(files("androidx.lifecycle:lifecycle-compiler"))
    probe(dependencyNotation = "androidx.lifecycle:lifecycle-compiler:2.8.0")
    probe(dependencies.create("androidx.lifecycle:lifecycle-compiler:2.8.0"))
    //noinspection LifecycleAnnotationProcessorWithJava8
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    probe(
        //noinspection LifecycleAnnotationProcessorWithJava8
        "androidx.lifecycle:lifecycle-compiler:2.8.0"
    )
    /* noinspection LifecycleAnnotationProcessorWithJava8 */ probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    // noinspection LifecycleAnnotationProcessorWithJava8
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")

    //noinspection LifecycleAnnotationProcessorWithJava8

    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    //noinspection All
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    //noinspection all
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    //noinspection Other, LifecycleAnnotationProcessorWithJava8
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    val a = "x"; val b = "androidx.lifecycle:lifecycle-compiler:2.8.0"
    probe(b)
    probe(if (other == "x") "androidx.lifecycle:lifecycle-compiler:2.8.0" else "y")
    probe(when { else -> "androidx.lifecycle:lifecycle-compiler:2.8.0" })
    label@ probe("androidx.lifecycle:lifecycle-compiler:2.8.0")
    (probe("androidx.lifecycle:lifecycle-compiler:2.8.0"))
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0").also { }
    probe("androidx.lifecycle:lifecycle-compiler:2.8.0") ?: Unit
    object { fun f() { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
    fun() { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    dependencies { implementation("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    kotlin { implementation("androidx.lifecycle:lifecycle-compiler:2.8.0"); probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    with(this) { implementation("androidx.lifecycle:lifecycle-compiler:2.8.0"); probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    listOf(1).map { x -> implementation("androidx.lifecycle:lifecycle-compiler:2.8.0") }
    foo = "androidx.lifecycle:lifecycle-compiler:2.8.0"
    fooo.bar = "androidx.lifecycle:lifecycle-compiler:2.8.0"
    `probe`("androidx.lifecycle:lifecycle-compiler:2.8.0")
    gen<String>("androidx.lifecycle:lifecycle-compiler:2.8.0")
    this@dependencies.implementation("androidx.lifecycle:lifecycle-compiler:2.8.0")
}
project.dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
project.run { dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
dependencies.implementation("androidx.lifecycle:lifecycle-compiler:2.8.0")
dependencies.apply { implementation("androidx.lifecycle:lifecycle-compiler:2.8.0") }
dependencies.add("probe", "androidx.lifecycle:lifecycle-compiler:2.8.0")
with(dependencies) { implementation("androidx.lifecycle:lifecycle-compiler:2.8.0") }
configurations { create("p2") { dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } } }
tasks.register("x") { doLast { dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } } }
pluginManager.withPlugin("nope") { dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
if (other == "y") { dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
fun deps() = dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
@Suppress("LifecycleAnnotationProcessorWithJava8")
fun deps2() { dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
@Suppress("LifecycleAnnotationProcessorWithJava8")
dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") }
val z by lazy { dependencies { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") } }
class K { fun String.dependencies(f: () -> Unit) = f(); fun g() { "x".dependencies { println("androidx.lifecycle:lifecycle-compiler:2.8.0") } } }
dependencies({ probe("androidx.lifecycle:lifecycle-compiler:2.8.0") })
dependencies(fun DependencyHandlerScope.() { probe("androidx.lifecycle:lifecycle-compiler:2.8.0") })
}
