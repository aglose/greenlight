package d.jvmanns

import androidx.compose.remote.creation.compose.text.RemoteTextStyle
import androidx.compose.remote.creation.compose.text.RemoteTextStyle.Companion.Default
import androidx.compose.runtime.Composable
import kotlinx.coroutines.flow.flow

class ViewLike @JvmOverloads constructor(context: Any, attrs: Any? = null, val style: RemoteTextStyle = Default.copy(fontFamily = null)) : Thread(Default.copy(fontFamily = null).toString()) { init { Default.copy(fontFamily = null) } }
class OverloadsList @[JvmOverloads Suppress("x")] constructor(val a: Int = 1) { init { Default.copy(fontFamily = null) } }
class OverloadsAll @JvmOverloads constructor(val a: Int = 1) : Thread(Default.copy(fontFamily = null).toString()) { init { Default.copy(fontFamily = null) } }
class SecondaryOverloads { init { Default.copy(fontFamily = null) }; @JvmOverloads constructor(a: Int = 1, b: Int = 2) { Default.copy(fontFamily = null) } }
class Overloading { @JvmOverloads fun f(a: Any = Default.copy(fontFamily = null), b: Any = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null) }
class Fields { @JvmField val a = Default.copy(fontFamily = null); lateinit var late: RemoteTextStyle; @Volatile var v: Any? = Default.copy(fontFamily = null); @Transient val t = Default.copy(fontFamily = null); private val p = Default.copy(fontFamily = null); protected val q = Default.copy(fontFamily = null) }
object Consts { const val A = "a"; val b = Default.copy(fontFamily = null); private val c = Default.copy(fontFamily = null); @JvmField val d = Default.copy(fontFamily = null) }
@JvmRecord data class Rec(val a: Any = Default.copy(fontFamily = null)) { init { Default.copy(fontFamily = null) } }
class Sync { @Synchronized fun f() = Default.copy(fontFamily = null); @Strictfp fun g() = Default.copy(fontFamily = null); external fun h(); @Throws(Exception::class) fun i() = Default.copy(fontFamily = null) }
@Composable fun Compose(style: RemoteTextStyle = Default.copy(fontFamily = null), content: @Composable () -> Unit = { Default.copy(fontFamily = null) }) { Default.copy(fontFamily = null) }
@Composable inline fun Inline(crossinline content: @Composable () -> Unit = { Default.copy(fontFamily = null) }) { Default.copy(fontFamily = null) }
val composable = @Composable { Default.copy(fontFamily = null) }
val composable2: @Composable () -> Unit = { Default.copy(fontFamily = null) }
val composed: Any @Composable get() = Default.copy(fontFamily = null)
fun flows() = flow { emit(Default.copy(fontFamily = null)) }
suspend fun suspending(a: Any = Default.copy(fontFamily = null)) { Default.copy(fontFamily = null) }
private suspend fun privateSuspending() { Default.copy(fontFamily = null) }
interface Ifc { suspend fun s() { Default.copy(fontFamily = null) }; val x: Any get() = Default.copy(fontFamily = null); private fun p() = Default.copy(fontFamily = null); @JvmDefault fun q() = Default.copy(fontFamily = null) }
fun interface Sam { fun run(): Any; fun other() = Default.copy(fontFamily = null) }
val sam = Sam { Default.copy(fontFamily = null) }
operator fun Int.invoke() = Default.copy(fontFamily = null)
infix fun Int.mix(o: Int) = Default.copy(fontFamily = null)
var topLevel: Any = Default.copy(fontFamily = null)
    get() { Default.copy(fontFamily = null); return field }
    set(value) { field = Default.copy(fontFamily = null) }
private var privateTop: Any = Default.copy(fontFamily = null)
    get() { Default.copy(fontFamily = null); return field }
@get:JvmName("nm") val jvmNamed get() = Default.copy(fontFamily = null)
@JvmField val topField = Default.copy(fontFamily = null)
@Deprecated("", level = DeprecationLevel.HIDDEN) val hiddenTop = Default.copy(fontFamily = null)
@Deprecated("", level = DeprecationLevel.HIDDEN) class HiddenClass { val x = Default.copy(fontFamily = null); init { Default.copy(fontFamily = null) } }
@JvmSynthetic fun syntheticFun(a: Any = Default.copy(fontFamily = null)) = Default.copy(fontFamily = null)
class SyntheticMembers { @JvmSynthetic fun f() = Default.copy(fontFamily = null); @JvmSynthetic internal val x get() = Default.copy(fontFamily = null); @get:JvmSynthetic @set:JvmSynthetic var y: Any = Default.copy(fontFamily = null) }
class Accessors { @setparam:Suppress("x") var a: Any = Default.copy(fontFamily = null); @property:Suppress("x") val b = Default.copy(fontFamily = null); @delegate:Suppress("x") val c by lazy { Default.copy(fontFamily = null) }; @delegate:JvmSynthetic val d by lazy { Default.copy(fontFamily = null) }; @delegate:Transient val e by lazy { Default.copy(fontFamily = null) }; @JvmSynthetic val f by lazy { Default.copy(fontFamily = null) } }
