plugins {
    id("com.android.library")
}

android {
    namespace = "test.places"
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

fake {
    anything(implementation("androidx.fragment:fragment-testing:1.9.2"))
    anything { implementation("androidx.fragment:fragment-testing:1.9.2") }
    anything({ implementation("androidx.fragment:fragment-testing:1.9.2") })
    anything(b = { implementation("androidx.fragment:fragment-testing:1.9.2") })
    anything(b = implementation("androidx.fragment:fragment-testing:1.9.2"))
    if (implementation("androidx.fragment:fragment-testing:1.9.2") == null) {}
    val x = listOf(1).map { implementation("androidx.fragment:fragment-testing:1.9.2") }
    listOf(1).map { it -> implementation("androidx.fragment:fragment-testing:1.9.2"); 1 }
    listOf(1).map { implementation("androidx.fragment:fragment-testing:1.9.2").dep }
    listOf(1).map { implementation("androidx.fragment:fragment-testing:1.9.2") == null }
    listOf(1).map { implementation("androidx.fragment:fragment-testing:1.9.2") === null }
    listOf(1).map { !(implementation("androidx.fragment:fragment-testing:1.9.2") == null) }
    listOf(1).map { implementation("androidx.fragment:fragment-testing:1.9.2") ?: 1 }
    listOf(1).map { implementation("androidx.fragment:fragment-testing:1.9.2") is Fake }
    listOf(1).map { "${implementation("androidx.fragment:fragment-testing:1.9.2")}" }
    listOf(1).map { try { implementation("androidx.fragment:fragment-testing:1.9.2") } catch (e: Exception) { implementation("androidx.fragment:fragment-testing:1.9.2") } finally { implementation("androidx.fragment:fragment-testing:1.9.2") } }
    listOf(1).map { do { implementation("androidx.fragment:fragment-testing:1.9.2") } while (false) }
    listOf(1).map { while (false) implementation("androidx.fragment:fragment-testing:1.9.2") }
    listOf(1).map { { implementation("androidx.fragment:fragment-testing:1.9.2") } }
    listOf(1).map { it; implementation("androidx.fragment:fragment-testing:1.9.2") }
    Runnable { implementation("androidx.fragment:fragment-testing:1.9.2") }
    Runnable({ implementation("androidx.fragment:fragment-testing:1.9.2") }).run()
    object : Runnable { override fun run() { implementation("androidx.fragment:fragment-testing:1.9.2"); dep = "androidx.fragment:fragment-testing:1.9.2" } }
    val o = object : Runnable { val y = run { implementation("androidx.fragment:fragment-testing:1.9.2") }; init { dep = "androidx.fragment:fragment-testing:1.9.2" }; override fun run() { listOf(1).forEach { implementation("androidx.fragment:fragment-testing:1.9.2") } } }
    val (p, q) = listOf(1, 2).map { implementation("androidx.fragment:fragment-testing:1.9.2") }
    self.apply { implementation("androidx.fragment:fragment-testing:1.9.2") }
    self.let { it.implementation("androidx.fragment:fragment-testing:1.9.2") }
    with(self) { implementation("androidx.fragment:fragment-testing:1.9.2") }
    run { implementation("androidx.fragment:fragment-testing:1.9.2") }
    val l by lazy { implementation("androidx.fragment:fragment-testing:1.9.2") }
    val d = { implementation("androidx.fragment:fragment-testing:1.9.2") }
    val e = lab@{ implementation("androidx.fragment:fragment-testing:1.9.2") }
    listOf(1).map lab@{ implementation("androidx.fragment:fragment-testing:1.9.2") }
    listOf(1).map(lab@{ implementation("androidx.fragment:fragment-testing:1.9.2") })
    listOf(1).map(({ implementation("androidx.fragment:fragment-testing:1.9.2") }))
    when { implementation("androidx.fragment:fragment-testing:1.9.2") == null -> {} }
    for (i in listOf(1).map { implementation("androidx.fragment:fragment-testing:1.9.2") }) {}
    class Local(val f: Fake) { val z = listOf(1).map { implementation("androidx.fragment:fragment-testing:1.9.2") }; constructor() : this(Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") }) }
}
abstract class ShapeA(val r: Any) { abstract fun x() }
class ShapeB(f: Fake) : ShapeA(f.apply { implementation("androidx.fragment:fragment-testing:1.9.2") }) { override fun x() {} }
class ShapeC(f: Fake) : List<Int> by listOf(1).map({ f.implementation("androidx.fragment:fragment-testing:1.9.2"); it })
enum class ShapeE(val f: Any) { A(Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") }) }
class ShapeF : ShapeA { constructor() : super(Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") }) { Fake().dep = "androidx.fragment:fragment-testing:1.9.2" }; override fun x() {} }
var shapeG: Any = 1
    get() = Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") }
    set(v) { Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") }; field = "androidx.fragment:fragment-testing:1.9.2" }
val shapeH by lazy { Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") } }
val shapeI: Any by lazy({ Fake().apply { dep = "androidx.fragment:fragment-testing:1.9.2" } })
fun shapeJ(f: Any = Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") }) = Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") }
interface ShapeK { fun x() { Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") } } }
object ShapeL { init { Fake().apply { implementation("androidx.fragment:fragment-testing:1.9.2") } } }
annotation class ShapeM(val s: String)
@ShapeM(s = "androidx.fragment:fragment-testing:1.9.2") fun shapeN() {}
typealias ShapeO = String
fun Fake.shapeP() = run { implementation("androidx.fragment:fragment-testing:1.9.2") }
val Fake.shapeQ: Any get() = run { implementation("androidx.fragment:fragment-testing:1.9.2") }

dependencies {
    debugImplementation("androidx.fragment:fragment-testing:1.9.2")
}
