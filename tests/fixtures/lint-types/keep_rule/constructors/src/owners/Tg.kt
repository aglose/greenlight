package owners

import java.lang.reflect.*
class Foo
annotation class Ann(val c: String = "x")
class OnlySec { init { Class.forName("a.b.OnlySecInit") }; constructor(a: Int) { println(a) }; constructor(b: String) { println(b) } }
class OnlySec1 { init { Class.forName("a.b.OnlySec1Init") }; constructor(a: Int) { println(a) } }
class OnlySecMem { init { Class.forName("a.b.OnlySecMemInit") }; constructor(a: Int) { Foo::class.java.getMethod("os") } }
class OnlySecMem2 { init { Foo::class.java.getMethod("os2") }; constructor(a: Int) { Class.forName("a.b.OnlySecMem2") } }
class SecDeleg(a: Int) { constructor() : this(1) { Class.forName("a.b.SecDeleg") }; init { Foo::class.java.getMethod("sd") } }
class SecDeleg2 { constructor(a: Int) : this() { Class.forName("a.b.SecDeleg2") }; constructor() { Foo::class.java.getMethod("sd2") } }
class PropInit { val m = Foo::class.java.getMethod("pi"); init { Class.forName("a.b.PropInit") } }
class NoCtor { init { Class.forName("a.b.NoCtor") } }
class NoCtorFlow { init { val m = Foo::class.java.getMethod("ncf"); m.invoke(null) } }
class TwoInitFlow { private val m: Method; init { m = Foo::class.java.getMethod("tif") }; init { m.invoke(null) } }
class AllDef(a: Int = 1, b: String = "") { init { Class.forName("a.b.AllDef") } }
class AllDef2 @JvmOverloads constructor(a: Int = 1, b: String = "") { init { Class.forName("a.b.AllDef2") } }
class SomeDef @JvmOverloads constructor(a: Int, b: String = "") { init { Class.forName("a.b.SomeDef") } }
class SomeDef2(a: Int, b: String = "") { init { Class.forName("a.b.SomeDef2") } }
private class PrivCls(a: Int) { init { Class.forName("a.b.PrivCls") } }
class PrivCtor private constructor(a: Int) { init { Class.forName("a.b.PrivCtor") } }
abstract class Abs { init { Class.forName("a.b.Abs") } }
sealed class Seal { init { Class.forName("a.b.Seal") } }
data class Dat(val a: Int = 0) { init { Class.forName("a.b.Dat") } }
@JvmInline value class Val(val a: Int) { init { Class.forName("a.b.Val") }; fun f() = Class.forName("a.b.ValF"); val g get() = Class.forName("a.b.ValG") }
enum class En { A, B; init { Class.forName("a.b.En") }; fun f() = Class.forName("a.b.EnF"); val p = Class.forName("a.b.EnP"); companion object { init { Class.forName("a.b.EnC") }; fun g() = Class.forName("a.b.EnCG") } }
enum class En2 { A { override fun f() = Class.forName("a.b.En2A") }, B { override fun f() = Class.forName("a.b.En2B"); val x = Foo::class.java.getMethod("en2b") }; abstract fun f(): Class<*> }
data object DObj { init { Class.forName("a.b.DObj") }; fun f() = Class.forName("a.b.DObjF") }
class Outer { inner class In { init { Class.forName("a.b.In") } }; class Ne { init { Class.forName("a.b.Ne") } }; companion object Named { init { Class.forName("a.b.Named") }; private val x = Class.forName("a.b.NamedX"); const val Y = "y" } }
class Generic<T>(t: T) { init { Class.forName("a.b.Generic") } }
class WithAnn @Deprecated("x") constructor() { init { Class.forName("a.b.WithAnn") } }
fun interface Fi { fun f(): Any; fun g() = Class.forName("a.b.FiG") }
object SL { val fi = Fi { Class.forName("a.b.FiL") }; val r = Runnable { Class.forName("a.b.R") }; val r2 = object : Runnable { init { Class.forName("a.b.R2") }; override fun run() { Class.forName("a.b.R2run") } } }
class SuperArg : Thread(Runnable { Class.forName("a.b.SuperArg") })
class SuperArg2 : Thread(Runnable { Foo::class.java.getMethod("superArg2") }) { init { Class.forName("a.b.SuperArg2Init") } }
class SuperArg3(m: Method = Foo::class.java.getMethod("superArg3")) { fun f() { Class.forName("a.b.SuperArg3") } }
