package p

import androidx.compose.remote.creation.compose.state.rs
import androidx.compose.remote.creation.compose.text.RemoteFontFamily
import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.runtime.Composable
import androidx.wear.compose.remote.material3.RemoteText
import kotlin.properties.Delegates

@Composable
fun Label(text: String, style: RemoteTextStyle = RemoteTextStyle(fontFamily = null), content: @Composable () -> Unit = { RemoteText("d".rs, fontFamily = null) }) {
    RemoteText(text.rs, style = style.merge(fontFamily = null))
    content()
}

fun styleOf(s: Any?) = RemoteTextStyle()
class ByCall(s: RemoteTextStyle) : Comparable<Int> by listOf(s.copy(fontFamily = null)).size
class Both(s: RemoteTextStyle = RemoteTextStyle()) : Comparable<Int> by listOf(s.copy(fontFamily = null)).size

fun flow(list: List<RemoteTextStyle>, map: MutableMap<Any, Any>, any: Any): RemoteTextStyle {
    val (a, b) = Pair(RemoteTextStyle(fontFamily = null), 1)
    for ((i, s) in list.withIndex()) { s.copy(fontFamily = null) }
    while (RemoteTextStyle(fontFamily = null) == any) { RemoteTextStyle(fontFamily = null) }
    do { RemoteTextStyle(fontFamily = null) } while (RemoteTextStyle(fontFamily = null) == any)
    try { RemoteTextStyle(fontFamily = null) } catch (e: Exception) { RemoteTextStyle(fontFamily = null) } finally { RemoteTextStyle(fontFamily = null) }
    map[RemoteTextStyle(fontFamily = null)] = RemoteTextStyle(fontFamily = null)
    map["a"] = RemoteTextStyle(fontFamily = null)
    map += "x" to RemoteTextStyle(fontFamily = null)
    map[RemoteTextStyle(fontFamily = null)]
    var i = 1
    i += RemoteTextStyle(fontFamily = null).hashCode()
    i = i + -RemoteTextStyle(fontFamily = null).hashCode()
    val f = RemoteTextStyle(fontFamily = null)::hashCode
    if (RemoteTextStyle(fontFamily = null) is Any && RemoteTextStyle(fontFamily = null) in list || RemoteTextStyle(fontFamily = null) !in list) { }
    when (val s = RemoteTextStyle(fontFamily = null)) {
        is Any if s.copy(fontFamily = null) == any -> s.copy(fontFamily = null)
        in listOf(s.copy(fontFamily = null)) -> 1
        else -> { s.copy(fontFamily = null) }
    }
    when { RemoteTextStyle(fontFamily = null) == any, any == RemoteTextStyle(fontFamily = null) -> 1 }
    val t = """a ${RemoteTextStyle(fontFamily = null)} b"""
    styleOf(s = RemoteTextStyle(fontFamily = null)).copy(fontFamily = null)
    val fam = (RemoteTextStyle(fontFamily = null) as RemoteTextStyle?)?.copy(fontFamily = null)?.merge(fontFamily = null) ?: RemoteTextStyle(fontFamily = null)
    list.forEach loop@{ s -> if (s == any) return@loop; s.copy(fontFamily = null) }
    listOf(*arrayOf(RemoteTextStyle(fontFamily = null)))
    any as? RemoteTextStyle ?: throw IllegalStateException(RemoteTextStyle(fontFamily = null).toString())
    @Suppress("x") RemoteTextStyle(fontFamily = null)
    label@ RemoteTextStyle(fontFamily = null)
    { RemoteTextStyle(fontFamily = null) }()
    (fun() = RemoteTextStyle(fontFamily = null))()
    lateinit var late: RemoteTextStyle
    late = RemoteTextStyle(fontFamily = null)
    val del by Delegates.observable(RemoteTextStyle(fontFamily = null)) { _, o, n -> o.copy(fontFamily = null) }
    val local: RemoteTextStyle
    local = RemoteTextStyle(fontFamily = null)
    return RemoteTextStyle(fontFamily = null)
    RemoteTextStyle(fontFamily = null)
}

object Tokens {
    val Body = RemoteTextStyle(fontFamily = null)
    @JvmField val Field = RemoteTextStyle(fontFamily = null)
    private val Private = RemoteTextStyle(fontFamily = null)
    internal val Internal = RemoteTextStyle(fontFamily = null)
    @JvmStatic val Static = RemoteTextStyle(fontFamily = null)
    val get: RemoteTextStyle get() { return RemoteTextStyle(fontFamily = null) }
    val list = listOf(RemoteTextStyle(fontFamily = null), Body.copy(fontFamily = null))
    @Deprecated("x") val Old = RemoteTextStyle(fontFamily = null)
    @Deprecated("x", ReplaceWith("Body")) val Old2 = RemoteTextStyle(fontFamily = null)
    @get:Composable val comp: RemoteTextStyle get() = RemoteTextStyle(fontFamily = null)
    val comp2: RemoteTextStyle @Composable get() = RemoteTextStyle(fontFamily = null)
}
enum class Kind(val style: RemoteTextStyle, val f: () -> RemoteTextStyle = { RemoteTextStyle(fontFamily = null) }) {
    A(RemoteTextStyle(fontFamily = null)) { val x = 1; override fun toString() = "${style.copy(fontFamily = null)}" },
    B(RemoteTextStyle(fontFamily = null), { RemoteTextStyle(fontFamily = null) });
    val s = style.copy(fontFamily = null)
    companion object { val D = RemoteTextStyle(fontFamily = null) }
}
interface Has { val s: RemoteTextStyle get() = RemoteTextStyle(fontFamily = null); companion object { val E = RemoteTextStyle(fontFamily = null) } }
abstract class Two(a: Any, b: Any = 1) { open val s = RemoteTextStyle(fontFamily = null); constructor() : this(RemoteTextStyle(fontFamily = null)) { RemoteTextStyle(fontFamily = null) } }
class Sub(a: Any = 1) : Two(RemoteTextStyle(fontFamily = null), b = RemoteTextStyle(fontFamily = null)) { override val s get() = super.s.copy(fontFamily = null) }
class SubTwo : Two { constructor(a: Int = 1) : super(RemoteTextStyle(fontFamily = null)) ; constructor(b: String) : this(b.length + RemoteTextStyle(fontFamily = null).hashCode()) }
fun interface Sam { fun go(s: RemoteTextStyle): Any }
val sam = Sam { it.copy(fontFamily = null) }
val sam2 = Sam { s -> s.copy(fontFamily = null) }
val nestedLambda = { a: Int -> { b: Int -> RemoteTextStyle(fontFamily = null) } }
tailrec fun rec(n: Int, s: RemoteTextStyle = RemoteTextStyle(fontFamily = null)): RemoteTextStyle = if (n == 0) s else rec(n - 1, s.copy(fontFamily = null))
operator fun RemoteTextStyle.get(x: Any) = this
val idx = RemoteTextStyle(fontFamily = null)[RemoteTextStyle(fontFamily = null)]
@JvmName("other") fun named() = RemoteTextStyle(fontFamily = null)
var prop: RemoteTextStyle = RemoteTextStyle(fontFamily = null)
    private set
var prop2: RemoteTextStyle? = null
    get() = field ?: RemoteTextStyle(fontFamily = null).also { field = it }
    set(v) { field = v?.copy(fontFamily = null) }
