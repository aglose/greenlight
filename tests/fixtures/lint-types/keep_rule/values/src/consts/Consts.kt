package consts

import consts.K.Companion.NAME
import consts.Holder.INNER as ALIASED

class K { companion object { const val NAME = "a.b.KName"; val VAL = "a.b.KVal"; var VAR = "a.b.KVar"; @JvmField val JF = "a.b.KJf"; @JvmStatic val JS = "a.b.KJs"; private const val P = "a.b.P" } }
object Holder { const val INNER = "a.b.Inner"; val lazyName by lazy { "a.b.Lazy" }; lateinit var late: String; val computed = "a.b." + INNER.length; val fromCall = listOf("x").first() }
enum class E(val cls: String) { A("a.b.EA") }
data class D(val name: String)
const val INT = 3

class Consts(p: String, private val q: String = "a.b.Q") {
    val fromP = p
    val fromQ = "a.b.$q"
    fun a01() { Class.forName(NAME) }
    fun a02() { Class.forName(ALIASED) }
    fun a03() { Class.forName(K.VAL) }
    fun a04() { Class.forName(K.VAR) }
    fun a05() { Class.forName(K.JF) }
    fun a06() { Class.forName(K.JS) }
    fun a07() { Class.forName(Holder.lazyName) }
    fun a08() { Class.forName(Holder.late) }
    fun a09() { Class.forName(Holder.computed) }
    fun a10() { Class.forName(Holder.fromCall) }
    fun a11() { Class.forName(E.A.cls) }
    fun a12(d: D) { Class.forName(d.name) }
    fun a13() { Class.forName(fromP) }
    fun a14() { Class.forName(fromQ) }
    fun a15() { listOf("a.b.X").forEach { Class.forName(it) } }
    fun a16() { listOf("a.b.X").forEach { n -> Class.forName(n) } }
    fun a17() { for (n in listOf("a.b.X")) Class.forName(n) }
    fun a18(n: String = "a.b.Dflt") { Class.forName(n) }
    fun a19() { val (a, b) = "a.b.X" to 1; Class.forName(a) }
    fun a20() { Class.forName("a.b.X$INT") }
    fun a21() { Class.forName("a.b.X" + 1) }
    fun a22() { Class.forName("a.b.X" + 'c') }
    fun a23() { Class.forName("a.b.${"X"}") }
    fun a24() { Class.forName("a.b.X" as String) }
    fun a25() { Class.forName("a.b.X".toString()) }
    fun a26() { Class.forName("a.b." .plus("X")) }
    fun a27() { Class.forName(android.content.Intent.ACTION_VIEW) }
    fun a28() { Class.forName(String.format("a.b.%s", "X")) }
    fun a29() { Class.forName(buildString { append("a.b.X") }) }
    fun a30() { val n: String = "a.b.X" ; run { Class.forName(n) } }
    fun a31() { val n = try { "a.b.X" } catch (e: Exception) { "a.b.Y" }; Class.forName(n) }
    fun a32(b: Boolean) { val n = when { b -> "a.b.X" else -> "a.b.Y" }; Class.forName(n) }
    fun a33(b: Boolean) { val n = if (b) "a.b.X" else "a.b.Y"; Class.forName(n) }
    fun a34() { var n = "a.b.X"; n += "Y"; Class.forName(n) }
    fun a35() { val n by lazy { "a.b.X" }; Class.forName(n) }
    fun a36() { val pkg = "a.b"; Class.forName("$pkg.X") }
    fun a37() { Class.forName(this@Consts.fromQ) }
    fun a38() { Class.forName(javaClass.name) }
    fun a39() { Class.forName(javaClass.`package`!!.name + ".X") }
    fun a40(a: Array<String>) { Class.forName(a[0]) }
    fun a41(d: D?) { Class.forName(d?.name ?: return) }
    fun a42() { Class.forName(("a.b.X")) }
    fun a43() { Class.forName(requireNotNull(q)) }
    fun a44() { Class.forName("a.b.X".replace("X", "Y")) }
    fun a45() { val n = NAME; val m = n; Class.forName(m) }
    fun a46() { Class.forName("a\u002eb.U") }
    fun a47() { Class.forName("a.b.\"Q`\\") }
    fun String.a48() { Class.forName(this) }
    fun a49() { Class.forName(System.getProperty("x")) }
    fun a50() { Class.forName(fieldInit) }
    private val fieldInit = compute()
    private fun compute() = "a.b.C"
}
