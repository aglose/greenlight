package common
import kotlin.reflect.KClass
const val C_NAME = "co.nst.Name"
const val C_PKG = "co.nst"
val V_NAME = "co.val.Name"
object Names { const val N = "co.obj.Name"; val M = "co.obj.Val"; @JvmField val F = "co.obj.Field"; val clazz: Class<*> = Shared::class.java; val typed: Class<Shared> = Shared::class.java; lateinit var late: Class<*>; val got: Class<Shared> get() = Shared::class.java }
open class Shared { open fun m() {}; val f = 1; class Nested; inner class Inner; companion object { val inst = Shared(); const val K = "co.comp.Name" } }
class Box<T>(val v: T, val c: Class<T>)
open class GBase<T : Any>(protected val type: Class<T>) { open val own: Class<*>? = null; fun kind(): Class<T> = type }
fun find(n: String): Class<*> = Class.forName(n, false, null)
fun shared(): Class<Shared> = Shared::class.java
fun use(vararg a: Any?) {}
inline fun <T> wrap(b: () -> T): T = b()
typealias SharedAlias = Shared
