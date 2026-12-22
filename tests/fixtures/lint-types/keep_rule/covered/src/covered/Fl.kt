@file:Suppress("X")
package covered
import androidx.annotation.keep.*
@UsesReflectionToAccessMethod(className = "a.b.Obj") object Ob { fun f() { Class.forName("a.b.Obj") }; val g = Class.forName("a.b.Obj"); init { Class.forName("a.b.Obj") } }
class Co { @UsesReflectionToAccessMethod(className = "a.b.Co") companion object { fun f() { Class.forName("a.b.Co") }; private val g = Class.forName("a.b.Co") } }
class Lo { fun f() { @UsesReflectionToAccessMethod(className = "a.b.Lo") class L { fun g() { Class.forName("a.b.Lo") } } }; fun h() { @UsesReflectionToAccessMethod(className = "a.b.Lo2") val r = object : Runnable { override fun run() { Class.forName("a.b.Lo2") } } }; fun i() { @UsesReflectionToAccessMethod(className = "a.b.Lo3") val r = Runnable { Class.forName("a.b.Lo3") } } }
class Pr { @setparam:UsesReflectionToAccessMethod(className = "a.b.Pr1") var a = Class.forName("a.b.Pr1"); @param:UsesReflectionToAccessMethod(className = "a.b.Pr2") val b = Class.forName("a.b.Pr2"); @property:UsesReflectionToAccessMethod(className = "a.b.Pr3") val c = Class.forName("a.b.Pr3"); @delegate:UsesReflectionToAccessMethod(className = "a.b.Pr4") val d by lazy { Class.forName("a.b.Pr4") }
 @set:UsesReflectionToAccessMethod(className = "a.b.Pr5") var e: Class<*>? = null
   get() = Class.forName("a.b.Pr5")
   set(v) { field = Class.forName("a.b.Pr5") }
 @all:UsesReflectionToAccessMethod(className = "a.b.Pr6") val f = Class.forName("a.b.Pr6")
 var g: Class<*>? = null
   @UsesReflectionToAccessMethod(className = "a.b.Pr7") set(v) { field = Class.forName("a.b.Pr7") }
 @field:[UsesReflectionToAccessMethod(className = "a.b.Pr8")] val h = Class.forName("a.b.Pr8")
}
class Cc { @UsesReflectionToAccessMethod(className = "a.b.Cc") constructor(a: Int) { Class.forName("a.b.Cc") }; init { Class.forName("a.b.Cc") } }
@UsesReflectionToAccessMethod(className = "a.b.En") enum class Ee { A { override fun f() = Class.forName("a.b.En") }; abstract fun f(): Any }
enum class Ef { @UsesReflectionToAccessMethod(className = "a.b.Ef") A { override fun f() = Class.forName("a.b.Ef") }; abstract fun f(): Any }
@UsesReflectionToAccessMethod(className = "a.b.Itf") interface Ig { fun f() = Class.forName("a.b.Itf"); companion object { val x = Class.forName("a.b.Itf") } }
fun lam() = run @UsesReflectionToAccessMethod(className = "a.b.Lam") { Class.forName("a.b.Lam") }
fun lam2() { @UsesReflectionToAccessMethod(className = "a.b.Lam2") Class.forName("a.b.Lam2") }
fun lam3() { val f = @UsesReflectionToAccessMethod(className = "a.b.Lam3") fun() { Class.forName("a.b.Lam3") } }
@UsesReflectionToAccessMethod(className = "a.b.Tl") val tl = Class.forName("a.b.Tl")
@UsesReflectionToAccessMethod(className = "a.b.Tl2") val tl2 get() = Class.forName("a.b.Tl2")
@UsesReflectionToAccessMethod(className = "a.b.Tl3") private val tl3 by lazy { Class.forName("a.b.Tl3") }
@UsesReflectionToAccessMethod(className = "a.b.Tl4") private val tl4 = lazy { Class.forName("a.b.Tl4") }
