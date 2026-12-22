package more

import androidx.annotation.keep.*

class Listener { fun m() {} ; @JvmField val f = 1 }
const val PK = "a.b"
val TV = "a.b"
class A(val held: Class<Listener>, p: Class<Listener>, q: String = "a.b.Q", val r: String = "a.b.R") {
  val a01 = object { val x = run { val l = Class.forName("a.b.A01"); l.getMethod("a01") } }
  fun a02() = object { val x = run { val l = Class.forName("a.b.A02"); l.getMethod("a02") } }
  fun a03() { class Loc { val x = run { val l = Class.forName("a.b.A03"); l.getMethod("a03") }; val y by lazy { val l = Class.forName("a.b.A03"); l.getMethod("a03y") } } }
  val a04 = Class.forName(q)
  val a05 = Class.forName(r)
  val a06 = run { Class.forName(r) }
  val a07 = Class.forName(this.r)
  val a08 = Class.forName(PK + ".A08")
  val a09 = Class.forName("$PK.A09")
  val a10 = Class.forName("$TV.A10")
  val a11 = Class.forName(TV + ".A11")
  val a12 = p.getMethod("a12")
  val a13 = held.getMethod("a13").also { it.isAccessible = true }
  val a14 = a08.getMethod("a14")
  val a15 = a13.invoke(null)
  val a16 = Listener::class.java.getField("a16").let { f -> f.isAccessible = true; f.get(null) }
  val a17 = Listener::class.java.getField("a17").run { isAccessible = true; get(null) }
  val a18 = run { val l = Class.forName("a.b.A18"); run { l.getMethod("a18") } }
  val a19 = run { var l: Class<*> = Listener::class.java; l = Class.forName("a.b.A19"); l.getMethod("a19") }
  val a20 = run { val l = held; l.getMethod("a20") }
  val a21 = run { val l = a08; l.getMethod("a21") }
  val a22 = run { val (l, m) = held to 1; l.getMethod("a22") }
  val a23 = run { val l = if (r == "") held else Listener::class.java; l.getMethod("a23") }
  val a24 = run { val l = if (r == "") a08 else Listener::class.java; l.getMethod("a24") }
  val a25 = listOf(held).map { it.getMethod("a25") }
  val a26 = listOf(a08).map { it.getMethod("a26") }
  val a27 = run { val o = Listener(); o.javaClass.getMethod("a27").invoke(o) }
  val a28 = run { val k = Listener::class.java.getConstructor(); k.newInstance() }
  val a29 = run { val s = Class.forName("a.b.A29").getMethods(); s.first { it.name == "a29" }.invoke(null) }
  val a30 = run { val s = Class.forName("a.b.A30").declaredFields; for (f in s) f.get(null) }
  val a31 = run { val c = Class.forName("a.b.A31") as Class<Listener>; c.newInstance() }
  val a32 = run { val c = Class.forName("a.b.A32"); c.newInstance() }
  val a33: Listener = run { val c = Class.forName("a.b.A33"); c.newInstance() as Listener }
  val a34 = Class.forName("a.b.A34").newInstance() as Listener
  val a35 = run { val c = Class.forName("a.b.A35").newInstance(); c as Listener }
  val a36 = run { val c = Class.forName("a.b.A36").getMethod("a36"); c.invoke(null) as Listener }
  @UsesReflectionToAccessMethod(className = "a.b.A37", methodName = "a37") val a37 = run { val c = Class.forName("a.b.A37"); c.getMethod("a37") }
  @UsesReflectionToAccessMethod(className = "a.b.A38", methodName = "a38") val a38 by lazy { Class.forName("a.b.A38").getMethod("a38") }
  @UsesReflectionToAccessMethod(classConstant = Listener::class, methodName = "a39") val a39 by lazy { val c = Listener::class.java; c.getMethod("a39") }
  val a40 = run { val n = PK; Class.forName(n) }
  val a41 = run { val n = "a.b.A41"; val c = Class.forName(n + ""); c }
  val a42 = run { val n = "a.b.A42" ; Class.forName(n.trim()) }
  val a43 = run { val n = "a43"; held.getMethod(n) }
  val a44 = run { val n = "a44"; held.getMethod("$n") }
  val a45 = run { val n = "a45"; held.getMethod(n + "x") }
  val a46 = run { val n = "a46"; held.getMethod("x$n") }
  val a47 = run { val n = "a47"; held.getField(if (true) n else "x") }
  val a48 = run { val n = 'c'; held.getField("a48" + n) }
  val a49 = run { val n = arrayOf("a49"); held.getField(n[0]) }
  val a50 = run { val n = "a50"; held.methods.first { it.name == "a50" + n }.invoke(null) }
  val a51 = run { val n = "a.b.A51"; Class.forName((n)) }
  val a52 = run { val n = "a.b.A52"; Class.forName(n as String) }
  val a53 = run { val n = "a53"; held.getMethod((n)) }
  var a54: Any? = null; set(v) { val l = Class.forName("a.b.A54"); l.getMethod("a54"); field = v }
  val a55: Any? get() { val n = "a.b.A55"; return Class.forName(n) }
}
enum class E(val c: Class<*>) { X(run { val l = Class.forName("a.b.EX"); l }); val e = run { val l = Listener::class.java; l.getMethod("e") } }
interface I { val x: Any? get() { val l = Class.forName("a.b.I"); return l.getMethod("i") }; companion object { @JvmField val y = run { val n = "a.b.IY"; Class.forName(n) } } }
object O : Any() { private val z = run { val n = "a.b.OZ"; Class.forName("$n") } }
