package nested

@get:JvmSynthetic val t01: Any get() = object : Runnable { override fun run() { Class.forName("a.b.T01") } }
@JvmSynthetic val t02: Any = object : Runnable { override fun run() { Class.forName("a.b.T02") } }
@JvmInline value class V(val x: Int) { val t03: Any get() = object : Runnable { override fun run() { Class.forName("a.b.T03") } }; init { object : Runnable { override fun run() { Class.forName("a.b.T04") } } }; fun t05() { object : Runnable { override fun run() { Class.forName("a.b.T05") } } }; val t06: Any get() { class L { fun f() { Class.forName("a.b.T06") } }; return 1 } }
class H @JvmSynthetic constructor(val x: Int) { init { object : Runnable { override fun run() { Class.forName("a.b.T07") } } } }
class H2 { init { object : Runnable { override fun run() { Class.forName("a.b.T08") } } } }
class H3(val x: Int) { init { object : Runnable { override fun run() { Class.forName("a.b.T09") } } } }
class H4(val x: Int = 1) { init { object : Runnable { override fun run() { Class.forName("a.b.T10") } } } }
class H5 { init { object : Runnable { override fun run() { Class.forName("a.b.T11") } } }; constructor() ; constructor(x: Int) }
object H6 { init { object : Runnable { override fun run() { Class.forName("a.b.T12") } } } }
class H7(val r: Any = { Class.forName("a.b.T13") }) { val q = { Class.forName("a.b.T14") } }
class H8(r: Any = 1) : java.util.ArrayList<Any>(listOf(object : Runnable { override fun run() { Class.forName("a.b.T15") } }))
enum class H9(val r: Any) { A(object : Runnable { override fun run() { Class.forName("a.b.T16") } }), B({ Class.forName("a.b.T17") }) { val y = Class.forName("a.b.T18"); override fun toString(): String { Class.forName("a.b.T19"); return "" } } }
annotation class J1(val x: Int) { companion object { val y: Any get() = Class.forName("a.b.T20") } }
class J2 { companion object { init { Class.forName("a.b.T21") }; val z = object { val w = Class.forName("a.b.T22"); fun q() { Class.forName("a.b.T23") } } } }
class J3 { private val a = lazy { Class.forName("a.b.T24") }; private val b: Any by lazy { object : Runnable { override fun run() { Class.forName("a.b.T25") } } } }
fun j4() { val x = object { val c = Class.forName("a.b.T26"); val d: Any get() = Class.forName("a.b.T27") } }
fun j5() { val x by lazy { Class.forName("a.b.T28") }; val y: () -> Unit = { fun inner() { Class.forName("a.b.T29") } } }
val j6: (Int) -> Any = fun(x: Int): Any { return Class.forName("a.b.T30") }
val j7 = object { init { Class.forName("a.b.T31") } }
class J8 { val a: Any; init { a = Class.forName("a.b.T32") }; val b: Any = run { val c = Class.forName("a.b.T33"); c } }
interface J9 { companion object { val x = Class.forName("a.b.T34"); fun y() { Class.forName("a.b.T35") } }; class N { val z = Class.forName("a.b.T36") }; object O { val z = Class.forName("a.b.T37") } }
private class K1 { private inner class Q { private fun f() { Class.forName("a.b.T38") } } }
class K2 { @JvmSynthetic internal fun f() { Class.forName("a.b.T39") }; var g: Any? = null; @JvmSynthetic set(v) { Class.forName("a.b.T40") } }
class K3<T : Any> { fun <R> T.f() where R : Any { Class.forName("a.b.T41") }; var T.g: Any; get() = Class.forName("a.b.T42"); set(v) { Class.forName("a.b.T43") } }
