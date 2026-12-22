@file:JvmMultifileClass
@file:JvmName("Mf")
package multi

val a01 = object : Runnable { override fun run() { Class.forName("a.b.A01") } }
val a02: Any get() = Class.forName("a.b.A02")
fun a03() { Class.forName("a.b.A03") }
class A { val a04 = Class.forName("a.b.A04"); fun a05() { Class.forName("a.b.A05") } }
object B { val a06 = Class.forName("a.b.A06") }
const val X = "a.b.X"
val a07 by lazy { Class.forName("a.b.A07") }
private val a08 = Class.forName("a.b.A08")
private fun a09() { Class.forName(X) }
