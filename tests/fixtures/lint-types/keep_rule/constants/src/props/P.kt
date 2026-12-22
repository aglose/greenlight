package props

import android.os.Build
const val N = 3
const val YES = true
const val PRE = "a.b."
val NC = 4
val NS = "Ns"
private val PN = 5
val T1 = "a.b.T1_$N"
val T2 = "a.b.T2_$NC"
val T3 = "a.b.T3_$NS"
val T4 = "a.b.T4_" + N
val T5 = "a.b.T5_" + NC
private val T6 = "a.b.T6_$N"
private val T7 = "a.b.T7_$NC"
private val T8 = "a.b.T8_" + NC
private val T9 = "a.b.T9_$NS"
val U1 = if (YES) "a.b.U1" else "z"
private val U2 = if (YES) "a.b.U2" else "z"
val U3 = System.getProperty("x")
val U4 = "a.b." + System.getProperty("x")
val U5 = "a.b.${System.getProperty("x")}"
private val U6 = System.getProperty("x") + "a.b"
private val U7 = "a.b.${System.getProperty("x")}"
val ARR = arrayOf("a.b.ARR", "z")
private val LST = listOf("a.b.LST")

class K(val p1: String = "a.b.P1", var p2: String = "a.b.P2", private var p3: String = "a.b.P3", internal val p4: String = "a.b.P4", val p5: String = PRE + "P5", val p6: String, private val arr: Array<String>, private val arrDef: Array<String> = arrayOf("a.b.ARRDEF")) {
    private val i1 = "a.b.I1_$N"
    private val i2 = "a.b.I2_$NC"
    private val i3 = "a.b.I3_" + NC
    private val i4 = "a.b.I4_$NS"
    private val i5 = "a.b.I5_$p6"
    private val i6 = "a.b.I6_" + p6
    private val i7 = PRE + "I7"
    val i8 = "a.b.I8_$N"
    val i9 = "a.b.I9_$NC"
    private val i10 = p6
    private val i11 = p6 + "x"
    private val i12 = p1
    private val i13 = p6.trim()
    private val i14 = "a.b.${p6.trim()}"
    private val i15: String? = null
    private val i16: String? = if (N > 1) null else "x"
    companion object {
        val c1 = "a.b.C1_$N"; val c2 = "a.b.C2_$NC"; private val c3 = "a.b.C3_$NC"; private val c4 = "a.b.C4_$NS"
        private val c5 = PRE + "C5"; private val c6 = "a.b.C6_" + NC
    }
    fun a01() { Class.forName(T1) }
    fun a02() { Class.forName(T2) }
    fun a03() { Class.forName(T3) }
    fun a04() { Class.forName(T4) }
    fun a05() { Class.forName(T5) }
    fun a06() { Class.forName(T6) }
    fun a07() { Class.forName(T7) }
    fun a08() { Class.forName(T8) }
    fun a09() { Class.forName(T9) }
    fun b01() { Class.forName(U1) }
    fun b02() { Class.forName(U2) }
    fun b03() { Class.forName(U3) }
    fun b04() { Class.forName(U4) }
    fun b05() { Class.forName(U5) }
    fun b06() { Class.forName(U6) }
    fun b07() { Class.forName(U7) }
    fun b08() { Class.forName(ARR[0]) }
    fun b09() { Class.forName(LST[0]) }
    fun p01() { Class.forName(p1) }
    fun p02() { Class.forName(p2) }
    fun p03() { Class.forName(p3) }
    fun p04() { Class.forName(p4) }
    fun p05() { Class.forName(p5) }
    fun p06() { Class.forName(p6) }
    fun p07(o: K) { Class.forName(o.p1) }
    fun p08(o: K) { Class.forName(o.p3) }
    fun p09() { Class.forName(this.p1) }
    fun p10() { Class.forName(arr[0]) }
    fun p11() { Class.forName(arrDef[0]) }
    fun p12() { Class.forName("$p1") }
    fun i01() { Class.forName(i1) }
    fun i02() { Class.forName(i2) }
    fun i03() { Class.forName(i3) }
    fun i04() { Class.forName(i4) }
    fun i05() { Class.forName(i5) }
    fun i06() { Class.forName(i6) }
    fun i07() { Class.forName(i7) }
    fun i08() { Class.forName(i8) }
    fun i09() { Class.forName(i9) }
    fun i10() { Class.forName(i10) }
    fun i11() { Class.forName(i11) }
    fun i12() { Class.forName(i12) }
    fun i13() { Class.forName(i13) }
    fun i14() { Class.forName(i14) }
    fun i15() { Class.forName(i15) }
    fun i16() { Class.forName(i16) }
    fun c01() { Class.forName(c1) }
    fun c02() { Class.forName(c2) }
    fun c03() { Class.forName(c3) }
    fun c04() { Class.forName(c4) }
    fun c05() { Class.forName(c5) }
    fun c06() { Class.forName(c6) }
    fun l01() { val n = 1; Class.forName("a.b.L01_$n") }
    fun l02() { val n = 1; Class.forName("a.b.L02_" + n) }
    fun l03() { Class.forName("a.b.L03_$NC") }
    fun l04() { Class.forName("a.b.L04_" + NC) }
    fun l05() { Class.forName("a.b.L05_${N}_$NS") }
    fun l06() { Class.forName("a.b.L06_$NS") }
    fun l07() { val b = true; Class.forName("a.b.L07_$b") }
    fun l08() { val c = 'c'; Class.forName("a.b.L08_$c") }
    fun l09() { val p = "x"; Class.forName("a.b.L09_$p$N") }
    fun l10() { val p = "x"; Class.forName("a.b.L10_$p" + 1) }
    fun l11() { Class.forName("a.b.L11_$PN") }
    fun l12(i: Int) { Class.forName("a.b.L12_$i") }
    fun l13() { Class.forName(if (Build.VERSION.SDK_INT >= 28) "a.b.L13" else "a.b.L13b") }
    fun l14() { val v = Build.VERSION.SDK_INT; Class.forName(if (v >= 28) "a.b.L14" else "a.b.L14b") }
    fun l15(s: String?) { Class.forName(if (s == null) "a.b.L15" else s) }
    fun l16(s: String) { Class.forName(if (s == "x" || YES) "a.b.L16" else s) }
    fun l17(s: String) { Class.forName(if (s == "x" && YES) "a.b.L17" else s) }
    fun l18(s: Any) { Class.forName(if (s is String) "a.b.L18" else "z") }
    fun l19(s: String) { Class.forName(if (s in listOf("x")) "a.b.L19" else "z") }
    fun l20(s: String) { Class.forName(if (s.isEmpty()) "a.b.L20" else "z") }
    fun l21(s: String) { Class.forName(if (!s.isEmpty()) "a.b.L21" else "z") }
    fun l22(b: Boolean) { Class.forName(if (!b) "a.b.L22" else "z") }
    fun l23() { val n = "a.b.L23"; if (n.length > 3 && YES) { listOf(1).forEach { Class.forName(n) } } }
    fun l24() { val n = "a.b.L24"; val o = "x"; if (o == "") { Class.forName(n) } }
    fun l25(n: String = "a.b.L25") { if (n != "") Class.forName(n) }
    fun l26(args: Array<String>) { Class.forName(args[0]) }
    fun l27(vararg args: String) { Class.forName(args[0]) }
    fun l28(m: Map<String, String>) { Class.forName(m["x"]) }
    fun l29() { val n = "a.b.L29"; if (n != "") { Class.forName("$n.X") } }
    fun l30() { if (NS != "") Class.forName("a.b.L30_$NS") }
    fun l31() { if (i7 != "") Class.forName(i7) }
    fun l32() { if (T9 != "") Class.forName(T9) }
    fun l33() { val n = "a.b.L33"; if (true) { if (n == "") {} else { Class.forName(n) } } }
    fun l34() { val n = "a.b.L34"; if (n == "") {}; Class.forName(n) }
    fun l35() { val n = "a.b.L35"; if (Class.forName(n) == null) {} }
    fun l36() { val n = "a.b.L36"; n.let { if (it != "") Class.forName(it) } }
    fun l37() { val n = "a.b.L37"; if (n.let { x -> x == "" }) else Class.forName(n) }
    fun l38(): String { val n = "a.b.L38"; return if (n == "") "x" else run { Class.forName(n).name } }
    fun l39() { val n = "a.b.L39"; val m = "$n.X"; if (n != "") Class.forName(m) }
    fun l40() { val n = "a.b.L40"; val m = "$n.X"; if (m != "") Class.forName(m) }
}
