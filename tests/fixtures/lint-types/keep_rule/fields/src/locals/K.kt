package locals

class Listener { fun m() {} ; val f = 1 }
fun <T> keep(x: T, f: (T) -> Unit = {}) = x
class Dl(x: Any?) { operator fun getValue(t: Any?, p: Any?): Any? = null }
class B(val pc: Class<Listener>, qc: Class<*>) {
  val a01 by lazy { val l = Class.forName("a.b.A01"); l.getMethod("a01") }
  val a02 by lazy { var l = Class.forName("a.b.A02"); l.getMethod("a02") }
  val a03 by lazy { val l = Listener::class.java; l.getMethod("a03") }
  val a04 by lazy { val l: Class<*> = Class.forName("a.b.A04"); l.getMethod("a04") }
  val a05 by lazy { val u = 1; Class.forName("a.b.A05").getMethod("a05") }
  val a06 by lazy { val l = qc; l.getMethod("a06") }
  val a07 by lazy { val l = pc; l.getMethod("a07") }
  val a08 by lazy { pc.getMethod("a08") }
  val a09 by lazy { qc.getMethod("a09") }
  val a10 by lazy { val m = Class.forName("a.b.A10").getMethod("a10"); m.invoke(null) }
  val a11 by lazy { val m = Class.forName("a.b.A11").getMethod("a11"); m }
  val a12 by lazy { val n = "a12"; Class.forName("a.b.A12").getMethod(n) }
  val a13 by lazy { val n = "a.b.A13"; Class.forName(n).getMethod("a13") }
  val a14 by lazy { val n = "a.b.A14"; Class.forName(n) }
  val a15 by lazy { Class.forName("a.b.A15").let { it.getMethod("a15") } }
  val a16 by lazy { Class.forName("a.b.A16").let { c -> c.getMethod("a16") } }
  val a17 by lazy { val l = Class.forName("a.b.A17"); l.getMethod("a17").invoke(null) }
  val a18 by lazy { val l = Class.forName("a.b.A18"); keep(l) { it.getMethod("a18") } }
  val a19 by lazy { val l = Class.forName("a.b.A19"); l.methods }
  val a20 by lazy { val l = Class.forName("a.b.A20"); l.getMethod("a20"); Class.forName("a.b.A20b").getMethod("a20b") }
  val a21 by lazy { val l = Class.forName("a.b.A21"); l.getConstructor().newInstance() }
  val a22 by lazy { val l = Class.forName("a.b.A22"); l.newInstance() }
  val a23 by lazy { val l: Class<*>; l = Class.forName("a.b.A23"); l.getMethod("a23") }
  val a24 by Dl(run { val l = Class.forName("a.b.A24"); l.getMethod("a24") })
  val a25: Any? by lazy { fun g() { val l = Class.forName("a.b.A25"); l.getMethod("a25") }; g() }
  val a26: Any? by lazy { object { fun g() { val l = Class.forName("a.b.A26"); l.getMethod("a26") } } }
  val b01 = run { val l = Class.forName("a.b.B01"); l.getMethod("b01") }
  val b02 = lazy { val l = Class.forName("a.b.B02"); l.getMethod("b02") }
  val b03 = keep(1) { val l = Class.forName("a.b.B03"); l.getMethod("b03") }
  val b04: () -> Unit = { val l = Class.forName("a.b.B04"); l.getMethod("b04") }
  val b05 = fun() { val l = Class.forName("a.b.B05"); l.getMethod("b05") }
  val b06 = run { val n = "a.b.B06"; Class.forName(n) }
  val b07 = run { val l = Listener::class.java; l.getMethod("b07") }
  val b08 = try { val l = Class.forName("a.b.B08"); l.getMethod("b08") } catch (e: Exception) { null }
  val b09 = run { var l = Class.forName("a.b.B09"); l.getMethod("b09") }
  @JvmField val b10 = run { val l = Class.forName("a.b.B10"); l.getMethod("b10") }
  private val b11 = run { val l = Class.forName("a.b.B11"); l.getMethod("b11") }
  val b12 = run { val l = pc; l.getMethod("b12") }
  init { val l = Class.forName("a.b.C01"); l.getMethod("c01") }
  val d01 get() = run { val l = Class.forName("a.b.D01"); l.getMethod("d01") }
  companion object { val e01 = run { val l = Class.forName("a.b.E01"); l.getMethod("e01") }; val e02 by lazy { val l = Class.forName("a.b.E02"); l.getMethod("e02") }; private val e03 = run { val l = Class.forName("a.b.E03"); l.getMethod("e03") } }
}
val t01 = run { val l = Class.forName("a.b.T01"); l.getMethod("t01") }
fun f() { val l01 by lazy { val l = Class.forName("a.b.L01"); l.getMethod("l01") } }
object O { val o01 = run { val l = Class.forName("a.b.O01"); l.getMethod("o01") } }
class C2(val x: Any? = run { val l = Class.forName("a.b.X01"); l.getMethod("x01") })
class C3 { val x: Any?; init { x = run { val l = Class.forName("a.b.X02"); l.getMethod("x02") } }; constructor() { val l = Class.forName("a.b.X03"); l.getMethod("x03") } }
enum class En(val c: Any?) { A(run { val l = Class.forName("a.b.En"); l.getMethod("en") }); }
open class Su(x: Any?); class Sv : Su(run { val l = Class.forName("a.b.Sv"); l.getMethod("sv") })
