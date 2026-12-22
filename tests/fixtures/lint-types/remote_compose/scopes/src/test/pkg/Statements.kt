package test.more

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext as C
import androidx.compose.ui.platform.LocalDensity as D
import kotlin.properties.ReadOnlyProperty

// A name wherever a statement can have one.

interface Shape
fun use(vararg any: Any?): Any = any
operator fun Any.invoke(vararg a: Any?): Any = a
fun Any.ext(vararg a: Any?): Any = a
class H { val fn: (Any) -> (Any) -> Any = { a -> { a } }; fun m(a: Any): (Any) -> Any = { a } }
infix fun Any.inf(a: Any): Any = a
fun <T> T.dsl(f: T.() -> Unit): T = this
annotation class M(val a: String = "", val b: Array<String> = [])

@Composable
@RemoteComposable
fun Callees(h: H, n: H?, any: Any) {
    ;{ D }()
    ;{ a: Any -> D }(C)
    h.m(D)(C)
    h.fn(D)(C)
    n?.m(D)?.invoke(C)
    n?.m(D)!!(C)
    (n?.m(D))?.invoke(C)
    use(D).ext(C)(D)
    h.dsl { use(D) }(C)
    val x = run { object : Shape { @Composable @RemoteComposable fun a() = D } }(C)
    val y = (object : Shape { @Composable @RemoteComposable fun a() = D })(C)
    (if (any == D) h.fn else h.fn)(C)
    (h.fn)(D)(C)

    use(use(D)(C))
    use({ D }())
    "${use(D)(C)}"
    any.(use(D))(C)
    `use`(D)
    use<Any>(D)
}

fun <T> use(a: Any): T = TODO()

@Composable
@RemoteComposable
fun Types(any: Any, l: List<Any>) {
    if (any is List<*> && (any as List<Any>).contains(D)) use(C)
    val a: Map<String, (Any) -> Any> = mapOf("a" to { D })
    val (x, y) = l.map { D } to { C }
    @M(b = ["a", "$any"]) val z = D
    val r: ReadOnlyProperty<Any?, Any> = ReadOnlyProperty { _, _ -> D }
    val del by r
    val del2 by D.ext(C) as ReadOnlyProperty<Any?, Any>
    var acc: Any = D
    acc = acc.let { D }
    l.forEachIndexed { i, _ -> if (i == 0) return@forEachIndexed else use(D) }
    l.associate { D to C }
    when { l.isEmpty() -> return; l.size > 1 && D == C -> throw Exception("$D") }
    when (val q = D) { C -> q; else -> D }
    when (D) { is Any -> { } }
    when (any) { is Int, is String -> D; !is Shape -> C }
    when (any) { in l, !in listOf(D) -> D; else -> { when (C) { D -> 1; else -> 2 } } }
    when (any) { is Int if any > 1 -> D; is String if use(D) == 1 -> C; else if C == D -> D; else -> C }
    try { throw Exception() } catch (e: Exception) { D } finally { }
    synchronized(D) { C }
    with(D) { this; C }
    val s = buildString { append(D); append("$C") }
    val f = @Composable { a: Any -> D }
    val g = suspend { a: Any -> D }
    val i: Int = if (any == D) 1 else return
    val j = any as? Int ?: run { use(D); return }
    val o = l + D - C
    val p = l[0].hashCode()..D.hashCode()
    val nn = null ?: D
    val nested = l.map { a -> l.map { b -> if (a == b) D else C } }
    val str = "a${"b${"c$D"}"}"
    val raw = """a${"""b$C"""}"""
    var i2 = 0
    i2 += D.hashCode()
    i2++
    l.filterNot { it == D }.takeIf { it.isNotEmpty() }?.first() ?: C
    assert(any != D) { "$C" }
    outer@ for (e in l) { inner@ for (g2 in l) { if (g2 == D) continue@outer; if (e == C) break@inner } }
    if (any == 1) { D } else if (any == 2) { C } else { D }
    if (any == 1) D else if (any == 2) C
    fun a(vararg b: Any = arrayOf(D)) = b
    a(b = arrayOf(D), )
    fun <T> T.b(c: T.() -> Any = { D }): Any where T : Any = c()
    object : Shape, Comparable<Any> { override fun compareTo(other: Any) = if (other == D) 1 else 0; override fun toString() = "$C"; val String.x get() = D }
    return
}

class Prop {
    @get:Composable @get:RemoteComposable val a: Any = D
    @get:Composable @get:RemoteComposable val b by lazy { D }
    var c: Any = D
        @Composable @RemoteComposable get
        set(value) { use(C) }
    val d: Any = D
        @Composable @RemoteComposable get() = field.ext(C)
    @Composable @RemoteComposable fun e(m: RemoteModifier = RemoteModifier, vararg a: Any = arrayOf(D)) { this.a; b }
    protected val f: Any @Composable @RemoteComposable get() { return D }
    val g: Any @Composable @RemoteComposable @JvmName("gg") get() { fun a() = D
        return a() }
    val h @Composable @RemoteComposable inline get() = D
    inline val i: Any @Composable @RemoteComposable get() = D
    abstract class Q { @get:Composable @get:RemoteComposable abstract val a: Any }
}
@Composable @RemoteComposable fun nullable(a: Any?) = a?.let { D } ?: run { C }
@Composable @RemoteComposable fun comment(/* D */ a: Any /* D */ = /* C */ D // D
) { /* D */ }
@Composable @RemoteComposable
fun <reified T> T.weird(
    a: Any = D,
): Any = D.ext(
    C,
)
    .ext(D)
    ?.ext(C)
