package quiet

import android.annotation.SuppressLint

class Listener { fun m() {} ; val f = 1 }
class S1 @SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") constructor(val a: Any? = Class.forName("a.b.S1a")) { init { Class.forName("a.b.S1b") } }
class S2 { @SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") constructor(); constructor(x: Int); init { Class.forName("a.b.S2") } }
class S3 { constructor(); @SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") constructor(x: Int); init { Class.forName("a.b.S3") } }
class S4 { @SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") constructor(); init { Class.forName("a.b.S4") } }
class S5() { @SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") constructor(x: Int) : this(); init { Class.forName("a.b.S5") } }
open class Su(x: Any?)
class S6 @SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") constructor() : Su(Class.forName("a.b.S6"))
class S7 @Suppress("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") constructor() { init { Class.forName("a.b.S7") } }
class S8 @SuppressLint("NewApi") constructor() { init { Class.forName("a.b.S8") } }
class S9 @SuppressLint("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") constructor() { init { val r = object { fun g() { Class.forName("a.b.S9") } } } }
class F(pc: String) {
  val a01 = run { val n = "a.b"; Class.forName("$n.A01") }
  val a02 = run { val n = "a.b"; Class.forName(n + ".A02") }
  val a03 = run { val n = 3; Class.forName("a.b.A03$n") }
  val a04 = run { val n = 3; Class.forName("a.b.A04" + n) }
  val a05 = run { val b = true; Class.forName(if (b) "a.b.A05" else "x") }
  val a06 = run { fun g(c: Class<*> = Listener::class.java, n: String = "a.b.A06") { c.getMethod("a06"); Class.forName(n) }; g() }
  val a07 = run { fun g(n: String = "a.b.A07") { Class.forName(n) }; g() }
  val a08 = run { val n = "a.b"; val m = "$n.A08"; Class.forName(m) }
  val a09 = run { val n = arrayOf("a.b.A09"); Class.forName(n[0]) }
  val a10 = run { val l = Listener(); l.javaClass.getMethod("a10") }
  val a11 = run { val l: Any = Listener(); l.javaClass.getMethod("a11") }
  val a12 = run { val c = Class.forName("a.b.A12") as Class<Listener>; c.getMethod("a12") }
  val a13 = run { val c = Class.forName("a.b.A13").asSubclass(Listener::class.java); c.getMethod("a13") }
  val a14 = run { val m = Listener::class.java.getMethod("a14"); m.isAccessible = true; m.invoke(null) }
  val a15 = run { val k = Listener::class; k.members }
  val a16 = run { val k = Listener::class; k.java.getMethod("a16") }
  val a17 = run { val c = Listener::class.java; val d = c; d.getMethod("a17") }
  val a18 = run { val ms = Listener::class.java.methods; ms.first { it.name == "a18" }.invoke(null) }
  val a19 = run { val n = "a19"; Listener::class.java.methods.first { it.name == n }.invoke(null) }
  val a20 = run { val c = Class.forName("a.b.A20"); c.declaredFields.first { it.name == "a20" }.get(null) }
  val a21 = run { val c = Class.forName("a.b.A21"); val k = c.getConstructor(String::class.java); k.newInstance("a21") }
  val a22 = run { val o = Class.forName("a.b.A22").newInstance(); o as Listener }
  val a23 = run { val o = Class.forName("a.b.A23").getConstructor().newInstance(); o as Listener }
  val a24 = run { val n: String; n = "a.b.A24"; Class.forName(n) }
  val a25 = run { for (n in listOf("a.b.A25")) Class.forName(n); 1 }
  val a26 = run { val (n, m) = "a.b" to "c"; Class.forName(n) }
  val a27 = run { val cl = F::class.java.classLoader!!; val c = cl.loadClass("a.b.A27"); c.getMethod("a27") }
  val a28 = F::class.java.classLoader!!.loadClass("a.b.A28").getMethod("a28")
  val a29 = run { val t = arrayOf<Class<*>>(String::class.java); Listener::class.java.getMethod("a29", *t) }
  val a30 = run { val t = String::class.java; Listener::class.java.getMethod("a30", t) }
  val a31 = run { val c: Class<out Listener> = Listener::class.java; c.getMethod("a31") }
  val a32 = run { val c: Class<out Listener> = Listener().javaClass; c.getMethod("a32") }
}
