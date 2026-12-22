package places

open class S(val r: Any)
interface D
class DI(val r: Any) : D
class A1(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P01") } })
class A2(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P02") } })
class A3 private constructor(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P03") } })
class A4 @JvmOverloads constructor(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P04") } }, val b: Int = 1)
class A5(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P05") } }, val b: Int)
@JvmInline value class A6(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P06") } })
@JvmInline value class A7(val r: () -> Any = { Class.forName("a.b.P07") })
enum class A8(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P08") } }) { X }
sealed class A9(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P09") } })
class B1 { inner class I(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P10") } }) }
class B2 { constructor(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P11") } }) }
class B3 { constructor(r: Any = { Class.forName("a.b.P12") }) { Class.forName("a.b.B3") } }
class B4 : S { constructor() : super(object : Runnable { override fun run() { Class.forName("a.b.P13") } }) }
class B5 : S { constructor() : super({ Class.forName("a.b.P14") }) }
class B6 : S(object : Runnable { override fun run() { Class.forName("a.b.P15") } })
class B7 : S({ Class.forName("a.b.P16") })
object B8 : S(object : Runnable { override fun run() { Class.forName("a.b.P17") } })
object B9 : S({ Class.forName("a.b.P18") })
class C1 { companion object : S(object : Runnable { override fun run() { Class.forName("a.b.P19") } }) }
val c2 = object : S(object : Runnable { override fun run() { Class.forName("a.b.P20") } }) {}
val c3 = object : S({ Class.forName("a.b.P21") }) {}
fun c4() = object : S(object : Runnable { override fun run() { Class.forName("a.b.P22") } }) {}
fun c5() = object : S({ Class.forName("a.b.P23") }) {}
class C6 : D by DI(object : Runnable { override fun run() { Class.forName("a.b.P24") } })
class C7 : D by DI({ Class.forName("a.b.P25") })
enum class C8(val r: Any) { X(object : Runnable { override fun run() { Class.forName("a.b.P26") } }), Y(object : Runnable { override fun run() { Class.forName("a.b.P27") } }) { } }
enum class C9 { X { val q = object : Runnable { override fun run() { Class.forName("a.b.P28") } }; init { object : Runnable { override fun run() { Class.forName("a.b.P29") } } } }; }
interface D1 { fun f(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P30") } }) }
interface D2 { fun f(r: Any = { Class.forName("a.b.P31") }) }
interface D3 { fun f(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P32") } }) {} }
abstract class D4 { abstract fun f(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P33") } }) }
@JvmOverloads fun d5(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P34") } }) {}
fun d6(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P35") } }) {}
fun d7(r: () -> Any = { Class.forName("a.b.P36") }) {}
inline fun d8(r: () -> Any = { Class.forName("a.b.P37") }) {}
@JvmSynthetic fun d9(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P38") } }) {}
@get:JvmSynthetic val e1 by lazy { Class.forName("a.b.P39") }
@delegate:JvmSynthetic val e2 by lazy { Class.forName("a.b.P40") }
@get:JvmSynthetic val e3: Any = object : Runnable { override fun run() { Class.forName("a.b.P41") } }
@get:Deprecated("x", level = DeprecationLevel.HIDDEN) val e4: Any get() = object : Runnable { override fun run() { Class.forName("a.b.P42") } }
class E5 { @JvmSynthetic val a = object : Runnable { override fun run() { Class.forName("a.b.P43") } }; @JvmField @JvmSynthetic val b = object : Runnable { override fun run() { Class.forName("a.b.P44") } }; @field:JvmSynthetic private val c = Class.forName("a.b.E5c"); @JvmSynthetic var d: Any? = Class.forName("a.b.E5d") }
object E6 { @JvmSynthetic val a = Class.forName("a.b.E6a"); @JvmSynthetic @JvmField val b = Class.forName("a.b.E6b") }
class E7 { companion object { @JvmSynthetic val a = Class.forName("a.b.E7a"); @JvmField @JvmSynthetic val b = Class.forName("a.b.E7b"); val c = Class.forName("a.b.E7c") } }
interface E8 { companion object { @JvmSynthetic val a = Class.forName("a.b.E8a"); val c = Class.forName("a.b.E8c"); val d by lazy { Class.forName("a.b.E8d") }; private val e = Class.forName("a.b.E8e"); internal val f = Class.forName("a.b.E8f") } }
@JvmInline value class E9(val x: Int) { companion object { val c = Class.forName("a.b.E9c"); init { Class.forName("a.b.E9d") } }; object O { val c = Class.forName("a.b.E9e"); val d: Any get() = Class.forName("a.b.E9f"); init { Class.forName("a.b.E9g") } }; class P { val c = Class.forName("a.b.E9h"); val d: Any get() = Class.forName("a.b.E9i"); init { Class.forName("a.b.E9j") } }; val Int.q: Any get() = Class.forName("a.b.E9k") }
annotation class F1(val x: Int = 1) { object O { val c = Class.forName("a.b.F1c"); init { Class.forName("a.b.F1d") } } }
class F2 @JvmSynthetic constructor(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P45") } }) : S(object : Runnable { override fun run() { Class.forName("a.b.P46") } }) { val q = object : Runnable { override fun run() { Class.forName("a.b.P47") } } }
class F3 @JvmSynthetic constructor() : D by DI(object : Runnable { override fun run() { Class.forName("a.b.P48") } }) { val q = Class.forName("a.b.F3") }
class F4 @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(val r: Any = object : Runnable { override fun run() { Class.forName("a.b.P49") } }) : S(object : Runnable { override fun run() { Class.forName("a.b.P50") } }) { init { object : Runnable { override fun run() { Class.forName("a.b.P51") } } } }
typealias Syn = JvmSynthetic
class F5 { @get:Syn val a: Any get() = Class.forName("a.b.F5a"); @get:kotlin.jvm.JvmSynthetic val b: Any get() = Class.forName("a.b.F5b"); @get:[JvmSynthetic] val c: Any get() = Class.forName("a.b.F5c"); @get:[JvmName("q") JvmSynthetic] val d: Any get() = Class.forName("a.b.F5d") }
annotation class JvmFake; class F6 { @JvmFake val a: Any get() = Class.forName("a.b.F6a") }
suspend fun f7(r: Any = object : Runnable { override fun run() { Class.forName("a.b.P52") } }) { Class.forName("a.b.F7") }
class F8 { lateinit var x: Any; var y: Any = 1; private set; val z: Any = Class.forName("a.b.F8"); get() { Class.forName("a.b.F8b"); return field } }
