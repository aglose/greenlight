package delegates

import kotlin.properties.Delegates
import kotlin.reflect.KProperty

class Listener
class Holder(val f: () -> Any?) { operator fun getValue(t: Any?, p: KProperty<*>): Any? = f() }
fun hold(x: Any?, f: () -> Any?) = Holder(f)
object A {
  val a01 by lazy { Class.forName("a.b.A01") }
  val a02 by lazy { Class.forName("a.b.A02").getMethod("a02") }
  val a03 by lazy { val l = Class.forName("a.b.A03"); l.getMethod("a03") }
  val a04 by lazy { Class.forName("a.b.A04").getField("a04").get(null) }
  val a05 by lazy { val l = Class.forName("a.b.A05"); l.getField("a05").get(null) }
  val a06 by lazy { Class.forName("a.b.A06").getDeclaredConstructor().newInstance() }
  val a07: Any? by lazy { Class.forName("a.b.A07").getField("a07").get(null) }
  private val a08 by lazy { Class.forName("a.b.A08").getField("a08").get(null) }
  val a09 by Holder { Class.forName("a.b.A09").getField("a09").get(null) }
  val a10 by hold(Class.forName("a.b.A10")) { 1 }
  var a11: Any? by Delegates.observable(Class.forName("a.b.A11")) { _, _, _ -> Class.forName("a.b.A11b") }
  val a12 by lazy { Listener::class.java.getField("a12") }
  val a13 by lazy { Listener::class.java.getField("a13").get(null) }
  val a14 by lazy(LazyThreadSafetyMode.NONE) { Listener::class.java.getMethod("a14") }
  val a15 by lazy { Class.forName("a.b.A15"); 1 }
}
class B {
  val a01 by lazy { Class.forName("a.b.A01") }
  val a02 by lazy { Class.forName("a.b.A02").getMethod("a02") }
  val a03 by lazy { val l = Class.forName("a.b.A03"); l.getMethod("a03") }
  val a04 by lazy { Class.forName("a.b.A04").getField("a04").get(null) }
  val a05 by lazy { val l = Class.forName("a.b.A05"); l.getField("a05").get(null) }
  val a06 by lazy { Class.forName("a.b.A06").getDeclaredConstructor().newInstance() }
  val a07: Any? by lazy { Class.forName("a.b.A07").getField("a07").get(null) }
  private val a08 by lazy { Class.forName("a.b.A08").getField("a08").get(null) }
  val a09 by Holder { Class.forName("a.b.A09").getField("a09").get(null) }
  val a10 by hold(Class.forName("a.b.A10")) { 1 }
  var a11: Any? by Delegates.observable(Class.forName("a.b.A11")) { _, _, _ -> Class.forName("a.b.A11b") }
  val a12 by lazy { Listener::class.java.getField("a12") }
  val a13 by lazy { Listener::class.java.getField("a13").get(null) }
  val a14 by lazy(LazyThreadSafetyMode.NONE) { Listener::class.java.getMethod("a14") }
  val a15 by lazy { Class.forName("a.b.A15"); 1 }
  companion object {
    val c01 by lazy { Class.forName("a.b.A01") }
    val c02 by lazy { Class.forName("a.b.A02").getMethod("a02") }
    private val c03 by lazy { val l = Class.forName("a.b.A03"); l.getMethod("a03") }
  }
}
val t01 by lazy { Class.forName("a.b.A01") }
val t02 by lazy { Class.forName("a.b.A02").getMethod("a02") }
private val t03 by lazy { val l = Class.forName("a.b.A03"); l.getMethod("a03") }
interface I { companion object { val i01 by lazy { Class.forName("a.b.I01") } } }
enum class E { X; val e01 by lazy { Class.forName("a.b.E01") } }
fun f() { val l01 by lazy { Class.forName("a.b.L01").getMethod("l01") }; println(l01) }
fun g() = object { val o01 by lazy { Class.forName("a.b.O01").getMethod("o01") } }
