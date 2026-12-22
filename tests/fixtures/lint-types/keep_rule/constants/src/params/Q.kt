package params

const val N = 3
val NC = 4
private const val CS = "a.b.CS"
open class K(val p1: String = "a.b.P1", var p2: String = "a.b.P2", raw: String = "a.b.Raw", private val p3: String = "a.b.P3_$N", val p4: String = "a.b.P4_$NC", val p5: String = "a.b.P5_$raw", val p6: String? = null, val p7: String = CS) {
    init { Class.forName(p1) }
    init { p2 = "a.b.Init" }
    val f1 = Class.forName(p1)
    val f2 by lazy { Class.forName(p1) }
    val f3 get() = Class.forName(p1)
    val f4 = run { Class.forName(raw) }
    fun a01() { Class.forName(p2) }
    fun a02() { p2 = "a.b.A02"; Class.forName(p2) }
    fun a03() { Class.forName(p2); p2 = "a.b.A03" }
    fun a04() { Class.forName(p3) }
    fun a05() { Class.forName(p4) }
    fun a06() { Class.forName(p5) }
    fun a07() { Class.forName(p6) }
    fun a08() { Class.forName(p7) }
    fun a09() { if (p1 != "") Class.forName(p1) }
    fun a10() { listOf(1).forEach { Class.forName(p1) } }
    fun a11() { val o = object : Runnable { override fun run() { Class.forName(p1) } } }
    fun a12() { val n = p1; Class.forName(n) }
    fun a13() { Class.forName(p1 + ".X") }
    fun a14() { with("x") { Class.forName(p1) } }
    fun a15() { fun g() { Class.forName(p1) }; g() }
    fun a16() { class L { fun g() { Class.forName(p1) } } }
    inner class I { fun a17() { Class.forName(p1) } }
    fun a18() { Class.forName(this@K.p1) }
    fun a19() { Class.forName((p1)) }
    fun a20(d: String = "a.b.A20", c: Class<*> = Class.forName(d)) {}
    fun a21(d: String = CS) { Class.forName(d) }
    fun a22(d: String = "a.b.A22_$N") { Class.forName(d) }
    fun a23(d: String = p1) { Class.forName(d) }
    fun a24() { fun g(d: String = "a.b.A24") { Class.forName(d) } }
    fun a25() { val g = fun(d: String) { Class.forName(d) } }
    fun a26() { val g = { d: String -> Class.forName(d) } }
    fun a27() { try { } catch (e: Exception) { Class.forName(e.message) } }
    companion object { private const val PC = "a.b.Pc_$N"; private val pv = "a.b.Pv_$N"; private val pw = "a.b.Pw_${N}_$CS"; val px = "a.b.Px_${N}_$CS"; private val py = "$CS.Py"
        private val pz = ("a.b.Pz_$N"); private val qa = "a" + "b.$NC" }
    private val iv = "a.b.Iv_$CS"
    private val iw = "a.b.Iw_" + N
    private val ix = "a.b.Ix_" + 'c' + 1
    private val iy = ("a.b.Iy_$N")
    fun b01() { Class.forName(PC) }
    fun b02() { Class.forName(pv) }
    fun b03() { Class.forName(pw) }
    fun b04() { Class.forName(px) }
    fun b05() { Class.forName(py) }
    fun b06() { Class.forName(iv) }
    fun b07() { Class.forName(iw) }
    fun b08() { Class.forName(ix) }
    fun b09() { Class.forName(iy) }
    fun b10() { Class.forName(pz) }
    fun b11() { Class.forName(qa) }
    fun b12() { Class.forName("$iv.X") }
    fun b13() { Class.forName("$pv.X") }
    fun b14() { Class.forName("$pv.X$N") }
    fun b15() { val x = "$CS.X$N"; Class.forName(x) }
    fun b16() { val x = CS; Class.forName("$x.X$N") }
    fun b17() { val x = "$CS.X$N"; Class.forName("$x.X") }
    fun b18() { val x = "$CS.X$N"; Class.forName("$x.X$N") }
}
class Sub : K("z") { fun s01() { Class.forName(p1) } }
