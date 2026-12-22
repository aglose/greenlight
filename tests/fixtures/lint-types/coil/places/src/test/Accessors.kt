package test.accessors

import android.widget.ImageView
import coil3.load

val iv = ImageView(null)
@JvmInline value class Va(val v: ImageView) {
    val g get() = v.load(1) { error("getter") }
    val g2: Any get() { return v.load(1) { error("getter block") } }
    private val g3 get() = v.load(1) { error("private getter") }
    var g4: Any get() = v.load(1) { error("var getter") }; set(x) { v.load(1) { error("var setter") } }
    internal val g5 get() = v.load(1) { error("internal getter") }
    val Int.g6 get() = v.load(1) { error("extension getter") }
    @get:JvmName("gg") val g7 get() = v.load(1) { error("named getter") }
    init { v.load(1) { error("init") } }
    constructor(x: Int) : this(iv) { v.load(1) { error("ctor") } }
    private fun f() = v.load(1) { error("private fun") }
    internal fun f2() = v.load(1) { error("internal fun") }
    fun f3(x: Va = this) = v.load(1) { error("fun with Va") }
    override fun toString(): String { v.load(1) { error("override fun") }; return "" }
    companion object { val g get() = iv.load(1) { error("companion getter") }; val k = iv.load(1) { error("companion field") }; fun f() = iv.load(1) { error("companion fun") } }
    class N { val g get() = iv.load(1) { error("nested getter") } }
    object O { val g get() = iv.load(1) { error("nested object getter") } }
}
@JvmInline value class Vi(val v: Int) : Itf { override val p: Any get() = iv.load(1) { error("override getter in a value class") }; override var q: Any get() = 1; set(x) { iv.load(1) { error("override setter in a value class") } } }
interface Itf { val p: Any; var q: Any }
val Va.e get() = v.load(1) { error("extension getter on a value class") }
val Int.e: Va get() { v.load(1) { error("not here") }; iv.load(1) { error("extension getter of a value class type") }; TODO() }
val tv: Va get() { iv.load(1) { error("getter of a value class type") }; return Va(iv) }
var tw: Va get() { iv.load(1) { error("var getter of a value class type") }; return Va(iv) }
    set(x) { iv.load(1) { error("var setter of a value class type") } }
val tf: Va = run { iv.load(1) { error("field of a value class type") }; Va(iv) }
val tl: Va by lazy { iv.load(1) { error("delegate of a value class type") }; Va(iv) }
val res: Result<Int> get() { iv.load(1) { error("getter of Result") }; TODO() }
val du: kotlin.time.Duration get() { iv.load(1) { error("getter of Duration") }; TODO() }
val ui: UInt get() { iv.load(1) { error("getter of UInt") }; TODO() }
val uni: UInt? get() { iv.load(1) { error("getter of UInt?") }; TODO() }
val lui: List<UInt> get() { iv.load(1) { error("getter of List UInt") }; TODO() }
class C {
    val a: Va get() { iv.load(1) { error("C getter of a value class type") }; TODO() }
    private val b: Va get() { iv.load(1) { error("C private getter of a value class type") }; TODO() }
    var c: Va = Va(iv)
        get() { iv.load(1) { error("C var getter") }; return field }
        set(x) { iv.load(1) { error("C var setter") }; field = x }
    val Va.d get() = iv.load(1) { error("C extension getter") }
    private val e get() = iv.load(1) { error("C private getter") }
    private var f: Any = 1
        get() { iv.load(1) { error("C private var getter") }; return field }
        set(x) { iv.load(1) { error("C private var setter") }; field = x }
    protected val g get() = iv.load(1) { error("C protected getter") }
    internal val h get() = iv.load(1) { error("C internal getter") }
    @get:JvmSynthetic val i get() = iv.load(1) { error("C synthetic getter") }
    @JvmSynthetic val j = iv.load(1) { error("C synthetic field") }
    @get:JvmName("zz") val k get() = iv.load(1) { error("C named getter") }
    @Deprecated("", level = DeprecationLevel.HIDDEN) val l get() = iv.load(1) { error("C hidden getter") }
    inline val m get() = iv.load(1) { error("C inline getter") }
    inline val <reified T> List<T>.n get() = iv.load(1) { error("C reified getter") }
    var o: Any = 1
        private set(x) { iv.load(1) { error("C private setter") } }
    @delegate:Transient val p by lazy { iv.load(1) { error("C annotated delegate") } }
    fun va(a: Va) = iv.load(1) { error("C fun of a value class") }
    fun vr(): Va { iv.load(1) { error("C fun result of a value class") }; TODO() }
    fun vd(a: Va = run { iv.load(1) { error("C default of a value class") }; TODO() }) = Unit
    suspend fun sr(): Va { iv.load(1) { error("C suspend result") }; TODO() }
    constructor(a: Va) { iv.load(1) { error("C constructor of a value class") } }
    constructor(a: Int = run { iv.load(1) { error("C constructor default") }; 1 })
    private constructor(a: String) { iv.load(1) { error("C private constructor") } }
    operator fun Va.getValue(a: Any?, b: Any?): Any = iv.load(1) { error("C getValue") }
    inline fun <reified T> re() = iv.load(1) { error("C reified") }
    private inline fun <reified T> rep() = iv.load(1) { error("C private reified") }
    lateinit var q: ImageView
    companion object { private val r get() = iv.load(1) { error("C companion private getter") }; @JvmStatic val s get() = iv.load(1) { error("C static getter") } }
}
class Pc(val a: Va = run { iv.load(1) { error("primary default of a value class") }; TODO() })
data class Pd(val a: Va = run { iv.load(1) { error("data default of a value class") }; TODO() })
class Pv private constructor(val a: Any = iv.load(1) { error("private primary default") })
enum class Ec { A; val g get() = iv.load(1) { error("enum getter") }; companion object { val g get() = iv.load(1) { error("enum companion getter") } } }
interface Ig { val g: Va get() { iv.load(1) { error("interface getter of a value class") }; TODO() }; private val h get() = iv.load(1) { error("interface private getter") }; private fun i() = iv.load(1) { error("interface private fun") }; companion object { const val X = 1; fun j() = iv.load(1) { error("interface companion fun") } } }
annotation class Ao { companion object { fun j() = iv.load(1) { error("annotation companion fun") } } }
fun lo(b: Boolean) { val x: Int; if (b) { iv.load(1) { error("local") } }; fun Va.lf() = iv.load(1) { error("local fun on a value class") }; val y by lazy { iv.load(1) { error("local lazy") } } }
@Suppress("x") expect fun ex(a: Any = iv.load(1) { error("expect default") })
class Gp<T>(val t: T) { val g get() = iv.load(1) { error("generic getter") }; val <X> X.h get() = iv.load(1) { error("generic extension getter") } }
fun wh(a: Any?) { when { a is String if iv.load(1) { error("guard no subject") } == 1 -> 1 }; when (a) { is Int if a > 1 -> iv.load(1) { error("guarded body") }; is String if (a == "x" && iv.load(1) { error("guard and") } == 1) -> 1; else if iv.load(1) { error("else if") } == 1 -> 2; else -> 3 } }
