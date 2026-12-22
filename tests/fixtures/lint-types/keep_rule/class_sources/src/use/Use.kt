package use

import decls.*
class U : Sup() {
    fun s01() { sc.getMethod("s01") }
    fun s02() { sp.getMethod("s02") }
    fun s03() { sj.getMethod("s03") }
    fun s04() { sv?.getMethod("s04") }
}
class Use {
    fun a01(a: A) { a.c.getMethod("a01") }
    fun a02(a: A) { a.v?.getMethod("a02") }
    fun a03(a: A) { a.n.getMethod("a03") }
    fun a04(a: A) { a.pub.getMethod("a04") }
    fun a05(a: A) { a.jf.getMethod("a05") }
    fun a06(a: A) { a.jv?.getMethod("a06") }
    fun a07(a: A) { a.late.getMethod("a07") }
    fun a08(a: A) { a.g.getMethod("a08") }
    fun a09(a: A) { a.l.getMethod("a09") }
    fun a10(a: A) { a.pv?.getMethod("a10") }
    fun a11() { A.cp.getMethod("a11") }
    fun a12() { A.cj.getMethod("a12") }
    fun a13() { A.cs.getMethod("a13") }
    fun a14() { O.op.getMethod("a14") }
    fun a15() { O.oj.getMethod("a15") }
    fun a16() { O.ol.getMethod("a16") }
    fun a17() { top.getMethod("a17") }
    fun a18() { topv?.getMethod("a18") }
    fun a19() { topj.getMethod("a19") }
    fun a20() { topl.getMethod("a20") }
    fun a21(h: HasC) { h.hc.getMethod("a21") }
    fun a22() { E.X.c.getMethod("a22") }
    fun a23(e: E) { e.c.getMethod("a23") }
    fun a24(a: A) { with(a) { c.getMethod("a24"); jf.getMethod("a24j"); pub.getMethod("a24p") } }
    fun a25(a: A) { a.apply { c.getMethod("a25") } }
    fun a26(a: A) { val x = a.c; x.getMethod("a26") }
    fun a27(a: A) { val x = a.pub; x.getMethod("a27") }
    fun a28(a: A) { a.pv = Foo::class.java; a.pv!!.getMethod("a28") }
}
class Same(val c: Class<out Foo> = Bar::class.java, private val p: Class<Foo>? = null, val nd: Class<Foo>) {
    val pub: Class<out Foo> = Bar::class.java
    @JvmField val jf: Class<out Foo> = Bar::class.java
    @JvmField var jv: Class<Foo>? = null
    private var pv: Class<Foo>? = null
    private val plain: Class<out Foo> = Bar::class.java
    private lateinit var late: Class<Foo>
    fun b01() { c.getMethod("b01") }
    fun b02(o: Same) { o.c.getMethod("b02") }
    fun b03() { p?.getMethod("b03") }
    fun b04() { nd.getMethod("b04") }
    fun b05() { pub.getMethod("b05") }
    fun b06() { jf.getMethod("b06") }
    fun b07() { jv?.getMethod("b07") }
    fun b08() { pv?.getMethod("b08") }
    fun b09() { plain.getMethod("b09") }
    fun b10() { late.getMethod("b10") }
    fun b11(o: Same) { with(o) { c.getMethod("b11") } }
    fun b12(o: Same) { o.p!!.getMethod("b12") }
    val b13 = c.getMethod("b13")
    val b14 = nd.getMethod("b14")
    val b15 by lazy { c.getMethod("b15") }
    init { nd.getMethod("b16") }
    fun b17() { pv = Foo::class.java; pv!!.getDeclaredConstructor().newInstance() }
    fun b18() { val pv = plain; pv.getMethod("b18") }
    fun b19(plain: Class<Foo>) { plain.getMethod("b19") }
    fun b20(plain: Class<Foo>?) { plain?.getMethod("b20") }
    class N { fun b21(o: Same) { o.plain.getMethod("b21") } }
}
