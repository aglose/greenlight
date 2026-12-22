package test.expr

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.platform.LocalDensity as D

// UAST does not have what a call calls when that is no name: `use(D)` in `use(D)(C)`.

interface Shape
open class Base(vararg a: Any?) { open fun f(a: Any?) = a; val list = mutableListOf<Any?>() }
fun use(vararg any: Any?): Any = any
operator fun Any.invoke(vararg a: Any?): Any = a
operator fun Any.get(vararg a: Any?): Any = a
operator fun Any.set(vararg a: Any?) {}
operator fun Any.plus(a: Any): Any = a
operator fun Any.inc(): Any = this
operator fun Any.not(): Any = this
operator fun Any.compareTo(a: Any): Int = 1
infix fun Any.inf(a: Any): Any = a
inline fun <T> gen(a: T, f: (T) -> Unit = {}) {}

@Composable
@RemoteComposable
fun Callees(any: Any, p: Pair<Any, Any>, fs: List<(Any) -> Any>) {
    (D)(1)
    (D)
    ((D))(C)
    D.invoke(1)
    D { 1 }
    D(1) { C }
    use(D)(C)
    use(D)(C)(D)
    fs[0](D)
    fs[use(D) as Int](C)
    { a: Any -> D }(C)
    ({ D })()
    (fun(a: Any): Any { return D })(C)
    any[D, C]
    any[D] = C
    any[D, C] = D
    any[D][C]
    D[C][D]
    D inf C
    D inf C inf D
    D + C + D
    D < C
    !D
    D!!
    D as Any
    D as? Any
    D is Any
    D !is Any
    any === D
    any !== D
    any == D && any != C || D == C
    any in listOf(D)
    D to C to D
    (D to C).first
    p.first.let { D }
    any?.let { D } ?: C
    any?.f2(D)?.f2(C)
    D?.hashCode()
    -D.hashCode()
    var x: Any = D
    x = x + C
    x += D
    x++
    ++x
    x = if (any == D) C else if (any == C) D else use(D)
    x = when { any == D -> C; else -> { D } }
    x = when (any) { D, C -> D; in listOf(D) -> C; !in listOf(D) -> C; is Shape -> D; else -> C }
    x = try { D } catch (e: Exception) { C } finally { use(D) }
    x = run { D }
    x = object : Shape { val a = D }
    x = arrayOf(D, *arrayOf(C))
    x = "$D ${D} ${D.current} ${"$C"} ${if (any == D) C else D}"
    x = """$D ${C}"""
    x = "a" + D + "b" + C
    x = listOf(D).map { it to C }.filter { it.second == D }.fold(D as Any) { a, b -> C }
    x = ::D
    x = D::current
    x = D::class.java
    x = D::hashCode
    x = (D)::hashCode
    x = (D::class)
    x = use(D)::class
    @Suppress("X") D
    @Suppress("X") use(D)
    @Suppress("X") val q = D
    lab@ D
    x = lab@ { D }
    x = lab2@ fun(): Any = D
    for (i in 1..D.hashCode()) use(C)
    for (i in 1..10 step D.hashCode()) { use(C); if (any == D) continue; if (any == C) break }
    while (any == D) use(C)
    do use(D) while (any == C)
    do { val z = D } while (z == C)
    if (any == D) use(C)
    if (any == D) { } else use(C)
    if (any != D) else use(C)
    val (a, b) = D to C
    val (a1, _) = D to C
    val lz by lazy { D }
    val lz2: Any by lazy(LazyThreadSafetyMode.NONE) { D }
    lateinit var late: Any
    late = D
    gen(D) { C }
    gen<Any>(D)
    gen(a = D, f = { C })
    gen(f = { use(C) }, a = D)
    throw IllegalStateException(D.toString(), Exception(C.toString()))
}

fun Any.f2(a: Any) = a

@Composable
@RemoteComposable
fun Returns(any: Any, l: List<Any>): Any {
    l.forEach { return@forEach }
    l.map { if (it == D) return@map C; D }
    l.map(fun(it: Any): Any { if (it == D) return C; return D })
    val f: () -> Any = { D }
    val g: (Any) -> Any = { _ -> C }
    val h = suspend { D }
    fun lf(a: Any = D, b: () -> Any = { C }): Any = D
    fun Any.lext(): Any { return D }
    fun lnobody()
    tailrec fun t(n: Int): Any = if (n == 0) D else t(n - 1)
    class LC(val a: Any = D, b: Any = C) : Base(D, C), Comparable<Any> by any as Comparable<Any> {
        val c = D
        val d get() = D
        var e: Any = D
            set(value) { field = C }
        override fun f(a: Any?) = super.f(D)
        inner class I { val z = D }
        constructor(x: Int) : this(D, C) { use(D) }
        init { use(D) }
    }
    data class LD(val a: Any = D)
    val o = object : Base(D), Shape by object : Shape { val q = C } {
        val a = D
        val b by lazy { D }
        fun c(x: Any = D) = D
        init { use(D) }
    }
    if (any == D) return if (any == C) D else C
    return l.firstOrNull { it == D } ?: return C
}

@Composable
@RemoteComposable
fun Any.Exp() = use(this, D, this@Exp, { D })

@Composable @RemoteComposable fun WhenExp(a: Any) = when (a) { is Int -> D; D -> C; else -> null }

@Composable @RemoteComposable fun IfExp(a: Any) = if (a == D) C else D

@Composable @RemoteComposable fun LamExp(a: Any) = { D }

@Composable @RemoteComposable fun TryExp(a: Any) = try { D } catch (e: Exception) { C }

@Composable @RemoteComposable fun Def(a: Any = D, b: Any = if (a == D) C else D, vararg c: Any = arrayOf(D), d: Any = object : Shape { val a = D }, e: () -> Any = { D }) = Unit

@Composable @RemoteComposable @JvmOverloads fun Def2(a: Any = D, b: Any = a) = Unit

abstract class Abs { @Composable @RemoteComposable abstract fun f(a: Any = D); @Composable @RemoteComposable open fun g(a: Any = D) {} }
class Abs2 : Abs() { @Composable @RemoteComposable override fun f(a: Any) = use(D).let { }; @Composable @RemoteComposable override fun g(a: Any) = super.g(D) }
@Composable @RemoteComposable external fun ext(a: Any = D)
@Composable @RemoteComposable @Suppress("UNUSED") fun String?.nn(a: Any = D) = this ?: D
@Composable @RemoteComposable fun <T : Any> T.gen2(a: T, b: Any = D) where T : Shape = D
@Composable @RemoteComposable tailrec fun rec(n: Int, a: Any = D): Any = if (n == 0) D else rec(n - 1, C)
@Composable @RemoteComposable infix fun Any.inf2(a: Any) = D
@Composable @RemoteComposable operator fun Shape.plus(a: Any) = D
