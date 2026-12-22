package z

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import androidx.glance.wear.*

class Scope1 { val s = Default }
context(scope: Scope1) fun ctxFun() = Default.copy(fontFamily = null)
context(scope: Scope1) val ctxProp get() = Default.copy(fontFamily = null)
context(_: Scope1) private fun ctxFun2(a: Any = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)
class C1 {
    context(scope: Scope1) fun ctxFun() = Default.copy(fontFamily = null)
    companion object {
        @JvmStatic context(scope: Scope1) fun ctxFun() = Default.copy(fontFamily = null)
        @JvmStatic context(scope: Scope1) val p get() = Default.copy(fontFamily = null)
        @JvmStatic private fun priv() = Default.copy(fontFamily = null)
        @JvmStatic protected fun prot() = Default.copy(fontFamily = null)
        @JvmStatic internal fun inte() = Default.copy(fontFamily = null)
        @JvmStatic fun <T> gen(t: T): T where T : Any = t.also { Default.copy(fontFamily = null) }
        @JvmStatic fun arr(vararg t: Array<IntArray?>, f: suspend (Int) -> Unit): Nothing = throw Exception("${Default.copy(fontFamily = null)}")
        @JvmStatic fun dflt(a: Any = Default.copy(fontFamily = null)) { class S : GlanceWearWidgetService() { override val widget get() = TODO() } }
        @JvmStatic inline fun <T> inl(f: () -> T) = Default.copy(fontFamily = null)
        @JvmStatic inline fun <reified T> rei(f: () -> T) = Default.copy(fontFamily = null)
        @JvmStatic val o = object { val z = Default.copy(fontFamily = null) }
        @JvmStatic var v: Any get() = Default.copy(fontFamily = null)
            set(x) { Default.copy(fontFamily = null) }
        @JvmStatic val String.e get() = Default.copy(fontFamily = null)
        @JvmStatic operator fun invoke() = Default.copy(fontFamily = null)
        @JvmStatic external fun ext()
        @JvmStatic fun unres(a: MissingType) = Default.copy(fontFamily = null)
        @JvmStatic fun kc(a: kotlin.reflect.KClass<*>, b: Class<*>, c: Map.Entry<Int, Int>, d: (Int) -> Unit, e: Any?, f: dynamicx) = Default.copy(fontFamily = null)
        @JvmStatic fun nested(a: Scope1, b: C1.In, c: java.util.List<String>, d: MutableList<*>) = Default.copy(fontFamily = null)
        @JvmStatic fun comp(a: androidx.compose.ui.graphics.Color, b: androidx.compose.ui.unit.Dp) = Default.copy(fontFamily = null)
        @JvmStatic fun fn(a: (androidx.compose.ui.graphics.Color) -> Unit) = Default.copy(fontFamily = null)
        @JvmStatic fun self() = Default.copy(fontFamily = null).let { it.copy(fontFamily = null) }
    }
    class In
}
@PublishedApi internal fun pub() = Default.copy(fontFamily = null)
internal val int = Default.copy(fontFamily = null)
private class Priv(val a: RemoteTextStyle = Default.copy(fontFamily = null)) { private companion object { val x = Default.copy(fontFamily = null) } }
fun interface FI { fun go(); fun d() = Default.copy(fontFamily = null); private fun p() = Default.copy(fontFamily = null) }
annotation class An(val a: Int = 1) { companion object { val x = Default.copy(fontFamily = null); fun f() = Default.copy(fontFamily = null) } class N { val x = Default.copy(fontFamily = null) } }
@JvmInline value class Vc(val a: Int = Default.copy(fontFamily = null).hashCode()) {
    constructor(b: String) : this(Default.copy(fontFamily = null).hashCode())
    val g get() = Default.copy(fontFamily = null)
    override fun toString() = Default.copy(fontFamily = null).toString()
    fun m(a: Any = Default.copy(fontFamily = null)) = 1
    companion object { val x = Default.copy(fontFamily = null) }
    object O { val x = Default.copy(fontFamily = null); fun f() = Default.copy(fontFamily = null) }
}
data object Do { val x = Default.copy(fontFamily = null); override fun toString() = Default.copy(fontFamily = null).toString() }
expect class Ex { fun f() }
expect fun exf(): Any
actual fun acf(): Any = Default.copy(fontFamily = null)
open class Op protected constructor(a: Any = Default.copy(fontFamily = null), protected val b: Any = Default.copy(fontFamily = null)) { init { Default.copy(fontFamily = null) } }
class Op2 : Op(Default.copy(fontFamily = null)), Runnable by Runnable({ Default.copy(fontFamily = null) })
class Op3(x: Int = 1) : Op(Default.copy(fontFamily = null)), Runnable by Runnable({ Default.copy(fontFamily = null) })
class Op4(vararg x: Int) : Op(Default.copy(fontFamily = null)) { init { Default.copy(fontFamily = null) } }
class Op5(vararg val x: Any = arrayOf(Default.copy(fontFamily = null))) { init { Default.copy(fontFamily = null) } }
class Gen<T>(val x: T? = null) where T : Any { init { Default.copy(fontFamily = null) }; val i by lazy(LazyThreadSafetyMode.NONE) { Default.copy(fontFamily = null) } }
internal class Int1 internal constructor(val a: Any = 1) { init { Default.copy(fontFamily = null) } }
class Ctx1(private val scope: Scope1 = Scope1()) { init { with(scope) { s.copy(fontFamily = null) } }; private val z: Any = scope.s.copy(fontFamily = null); private var w: Any; init { w = Default.copy(fontFamily = null) } }
interface Ifc { companion object { @JvmField val a = Default.copy(fontFamily = null); const val B = 1; @JvmStatic fun s() = Default.copy(fontFamily = null) }; private val p get() = Default.copy(fontFamily = null) }
object Ob { @JvmStatic fun s(a: Any = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null); @JvmStatic private val y get() = Default.copy(fontFamily = null); lateinit var l: Any; init { l = Default.copy(fontFamily = null) } }
@Deprecated("x", level = DeprecationLevel.ERROR) fun dep() = Default.copy(fontFamily = null)
@Deprecated("x", level = DeprecationLevel.HIDDEN) val depp = Default.copy(fontFamily = null)
@Deprecated("x", level = DeprecationLevel.HIDDEN) class Depc { val x = Default.copy(fontFamily = null) }
@Deprecated("x", level = DeprecationLevel.HIDDEN) class Depserv : GlanceWearWidgetService() { override val widget get() = TODO() }
@SinceKotlin("99.0") fun since() = Default.copy(fontFamily = null)
@JvmSynthetic class Bad { val x = Default.copy(fontFamily = null) }
fun dup(a: Int) = Default.copy(fontFamily = null)
fun dup(b: Int) = Default.copy(fontFamily = null)
class Dupc { val x = Default.copy(fontFamily = null) }
class Dupc { val x = Default.copy(fontFamily = null) }
fun List<Int>.clash() = Default.copy(fontFamily = null)
fun List<String>.clash() = Default.copy(fontFamily = null)
val a1: Any; init { Default.copy(fontFamily = null) }
