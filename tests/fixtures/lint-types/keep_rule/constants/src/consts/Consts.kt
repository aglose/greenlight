package consts

const val DEBUG = true
const val OFF = false
const val N = 3
const val PRE = "a.b."
val NOTCONST = "a.b.NotConst"
val DERIVED = PRE + "Derived"
val DERIVED2 = "${PRE}Derived2"
private val PRIV = "a.b.Priv"
private var PRIVVAR = "a.b.PrivVar"
@JvmField val JF = "a.b.Jf"
object O { const val C = "a.b.O.C"; val V = "a.b.O.V"; @JvmField val J = "a.b.O.J"; @JvmStatic val S = "a.b.O.S"; private const val P = PRE + "P"; fun f() { Class.forName(P) } }
enum class En(val cls: String) { A("a.b.En.A"), B("a.b.En.B"); fun f() { Class.forName(cls) } }
class Foo { fun n() = "x" }

class K(val ctor: String, private val ctorDef: String = "a.b.CtorDef") {
    val assigned: String
    private val assigned2: String
    private val instVal = "a.b.InstVal"
    private val instCond = if (DEBUG) "a.b.CondA" else "a.b.CondB"
    companion object { private const val CC = "a.b.CC"; private val CV = "a.b.CV"; val CP = "a.b.CP"; const val NUM = 1 }
    init { assigned = "a.b.Assigned"; assigned2 = "a.b.Assigned2" }

    fun a01() { Class.forName(if (DEBUG) "a.b.A01" else "a.b.A01b") }
    fun a02() { Class.forName(if (OFF) "a.b.A02" else "a.b.A02b") }
    fun a03(b: Boolean) { Class.forName(if (b) "a.b.A03" else "a.b.A03b") }
    fun a04() { val b = true; Class.forName(if (b) "a.b.A04" else "a.b.A04b") }
    fun a05() { Class.forName(if (N > 2) "a.b.A05" else "a.b.A05b") }
    fun a06() { Class.forName(if (!DEBUG) "a.b.A06" else "a.b.A06b") }
    fun a07() { Class.forName(if ("a" == "a") "a.b.A07" else "a.b.A07b") }
    fun a08() { val n = "a.b.A08"; if (n != "") Class.forName(n) }
    fun a09() { val n = "a.b.A09"; if (n.isNotEmpty()) { Class.forName(n) } }
    fun a10() { val n = "a.b.A10"; if (n.isNotEmpty()) { val m = n; Class.forName(m) } }
    fun a11() { val n = "a.b.A11"; val x = if (n == "") "z" else Class.forName(n).name }
    fun a12(n: String = "a.b.A12") { Class.forName(n) }
    fun a13(n: String? = null) { Class.forName(n ?: "a.b.A13") }
    fun a14(n: String? = null) { Class.forName(n!!) }
    fun a15() { val n = "a.b.A15"; Class.forName(n!!) }
    fun a16() { Class.forName(arrayOf("a.b.A16", "x")[0]) }
    fun a17() { val a = arrayOf("a.b.A17", "x"); Class.forName(a[0]) }
    fun a18() { Class.forName(listOf("a.b.A18")[0]) }
    fun a19() { Class.forName(NOTCONST) }
    fun a20() { Class.forName(DERIVED) }
    fun a21() { Class.forName(DERIVED2) }
    fun a22() { Class.forName(PRIV) }
    fun a23() { Class.forName(PRIVVAR) }
    fun a24() { Class.forName(JF) }
    fun a25() { Class.forName(O.C) }
    fun a26() { Class.forName(O.V) }
    fun a27() { Class.forName(O.J) }
    fun a28() { Class.forName(O.S) }
    fun a29() { Class.forName(En.A.cls) }
    fun a30(e: En) { Class.forName(e.cls) }
    fun a31() { Class.forName(ctor) }
    fun a32() { Class.forName(ctorDef) }
    fun a33() { Class.forName(assigned) }
    fun a34() { Class.forName(assigned2) }
    fun a35() { Class.forName(instVal) }
    fun a36() { Class.forName(instCond) }
    fun a37() { Class.forName(CC) }
    fun a38() { Class.forName(CV) }
    fun a39() { Class.forName(K.CP) }
    fun a40() { Class.forName("a.b.A40_" + NUM) }
    fun a41() { Class.forName("a.b.A41_$NUM") }
    fun a42() { Class.forName("a.b.A42_${1 + 2}") }
    fun a43() { Class.forName("a.b.A43_${'x'}") }
    fun a44() { Class.forName("a.b.A44_" + 'x') }
    fun a45() { Class.forName("a.b.A45_" + null) }
    fun a46() { Class.forName("a.b." + "A" + 4 + 6) }
    fun a47() { Class.forName("""a.b.A47""") }
    fun a48() { Class.forName("a.b.A48".trim()) }
    fun a49() { Class.forName("a.b.A49".replace("a", "b")) }
    fun a50() { Class.forName("a.b.A50".toString()) }
    fun a51() { Class.forName("a.b." + Foo::class.java.simpleName) }
    fun a52() { Class.forName("a.b.A52" as String) }
    fun a53() { Class.forName(("a.b." + "A53")) }
    fun a54() { Class.forName("a.b.\u0041\u0035\u0034") }
    fun a55() { Class.forName("a.b.${"A55"}") }
    fun a56() { Class.forName("a.b.A56_${N}_${DEBUG}") }
    fun a57() { Class.forName("a.b.A57_${N.toString()}") }
    fun a58() { Class.forName("a.b.A58_${Foo().n()}") }
    fun a59() { Class.forName("a.b.A59".also { println(it) }) }
    fun a60() { Class.forName("a.b.A60".let { it }) }
    fun a61() { for (n in arrayOf("a.b.A61")) Class.forName(n) }
    fun a62() { listOf("a.b.A62").forEach { Class.forName(it) } }
    fun a63() { listOf("a.b.A63").forEach { n -> Class.forName(n) } }
    fun a64() { val n by lazy { "a.b.A64" }; Class.forName(n) }
    fun a65() { val (n, m) = "a.b.A65" to "x"; Class.forName(n) }
    fun a66() { val n: String; n = "a.b.A66"; Class.forName(n) }
    fun a67() { var n = "a.b.A67"; Class.forName(n) }
    fun a68() { var n = "a.b.A68"; n += "x"; Class.forName(n) }
    fun a69() { var n = "a.b.A69"; Class.forName(n); n = "z" }
    fun a70() { val n = buildString { append("a.b.A70") }; Class.forName(n) }
    fun a71() { val n = when { DEBUG -> "a.b.A71" else -> "x" }; Class.forName(n) }
    fun a72() { val n = try { "a.b.A72" } catch (e: Exception) { "x" }; Class.forName(n) }
    fun a73() { val n = run { "a.b.A73" }; Class.forName(n) }
    fun a74() { val n: CharSequence = "a.b.A74"; Class.forName(n as String) }
    fun a75() { val n: Any = "a.b.A75"; if (n is String) Class.forName(n) }
    fun a76() { val n = "a.b.A76"; when (n) { "x" -> Class.forName(n) } }
    fun a77() { val n = "a.b.A77"; while (n != "") { Class.forName(n) } }
    fun a78() { val n = "a.b.A78"; val f = { Class.forName(n) }; f() }
    fun a79() { val n = "a.b.A79"; if (n == "x") return; Class.forName(n) }
    fun a80() { val n = "a.b.A80"; run { val n = "a.b.A80b"; Class.forName(n) } }
}
