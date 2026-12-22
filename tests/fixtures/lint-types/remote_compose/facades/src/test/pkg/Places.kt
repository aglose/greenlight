package test.places

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

// How often UAST has a remote composable of an object, by where the object is.

fun use(vararg any: Any?): Any = any
interface Sh
data class D1(val a: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }, var b: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity })
data class D2(val a: Any = 1, val x: Int) { val b = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }; @Composable @RemoteComposable fun j() = LocalDensity }
class C1 {
    companion object {
        val a = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        private val a1 = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        @JvmField val b = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        lateinit var c: Any
        val d by lazy { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
        @JvmStatic val e = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        val f: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
            get() = field
        internal var g: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
            private set
        init { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
        fun h(a: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        object Nest { val a = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }; @JvmStatic @Composable @RemoteComposable fun i() = LocalDensity }
        val lam: () -> Any = { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
        @JvmStatic fun st() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        @JvmStatic @JvmOverloads fun st2(a: Int = 1) = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        @JvmStatic val g3 get() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        @JvmStatic var g4: Any
            get() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
            set(v) { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
    }
}
interface I1 {
    companion object {
        val a = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        @JvmField val b = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        @JvmStatic @Composable @RemoteComposable fun i() = LocalDensity
        @JvmStatic @Composable @RemoteComposable private fun p() = LocalDensity
    }
    val x: Any get() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    private fun p() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @Composable @RemoteComposable private fun q() = LocalDensity
}
object O1 {
    val a = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @JvmField val b = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @JvmStatic val c = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    init { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
    val d by lazy { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
    @JvmStatic val e: Any @Composable @RemoteComposable get() = LocalDensity
}
data object O2 { val a = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }; @Composable @RemoteComposable fun i() = LocalDensity }
class C2 {
    val a = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    var b: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    val c by lazy { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
    @JvmField val d = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    private val e = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    private val f get() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    var g: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
        set(value) { field = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
    private val h: Any @Composable @RemoteComposable get() = LocalDensity
    private var k: Any
        @Composable @RemoteComposable get() = LocalDensity
        private set(v) { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
    lateinit var l: Any
    companion object {}
    init { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
    constructor()
    constructor(a: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
    fun String.ex() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    suspend fun su() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @JvmSynthetic fun sy() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    inline fun <reified T> re() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @Deprecated("", level = DeprecationLevel.HIDDEN) fun hi() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @Deprecated("", level = DeprecationLevel.HIDDEN) val hv = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @SinceKotlin("99.0") val sv = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @JvmSynthetic val yv = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @get:JvmSynthetic val yg = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
    @delegate:Transient val dt by lazy { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
}
val t1 = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
private val t2 = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
val t3 by lazy { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }
val t4 get() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
private val t5 get() = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
private val t6: Any @Composable @RemoteComposable get() = LocalDensity
@JvmField val t7 = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
var t8: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
@get:JvmName("x") val t9: Any @Composable @RemoteComposable get() = LocalDensity
@Deprecated("", level = DeprecationLevel.HIDDEN) val t10 = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
@Deprecated("", level = DeprecationLevel.HIDDEN) class Hid { @Composable @RemoteComposable fun i() = LocalDensity }
@SinceKotlin("99.0") class Hid2 { @Composable @RemoteComposable fun i() = LocalDensity }
private class Pri { @Composable @RemoteComposable fun i() = LocalDensity; companion object { @JvmStatic @Composable @RemoteComposable fun i() = LocalDensity } }
annotation class An { companion object { @Composable @RemoteComposable fun i() = LocalDensity; val a = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } } }
fun interface Fu { @Composable @RemoteComposable fun i(a: Any)
  @Composable @RemoteComposable fun j() = LocalDensity }
val fu = Fu { LocalDensity }
class Del(s: Sh) : Sh by object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }
class Del2(s: Sh = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) : Sh by s
sealed class Se { data class A(val a: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) : Se(); object B : Se() { @Composable @RemoteComposable fun i() = LocalDensity } }
enum class E1(val a: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) { A, B(object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }), C { @Composable @RemoteComposable fun i() = LocalDensity }; companion object { @JvmStatic @Composable @RemoteComposable fun i() = LocalDensity } }
@JvmRecord data class Re(val a: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) { @Composable @RemoteComposable fun i() = LocalDensity }
class Ov { @Composable @RemoteComposable fun a() = LocalDensity; @Composable @RemoteComposable fun a() = LocalDensity }
class Dup { @Composable @RemoteComposable fun a() = LocalDensity }
class Dup { @Composable @RemoteComposable fun a() = LocalDensity }
@Composable @RemoteComposable fun red(a: Int) = LocalDensity
@Composable @RemoteComposable fun red(a: Int) = LocalDensity
abstract class Pr protected constructor(a: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) { protected constructor() : this(object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) }
class In1 internal constructor(a: Any = object : Sh { @Composable @RemoteComposable fun i() = LocalDensity }) { init { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } } }
class Pc private constructor(val a: Any = 1) { init { object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } } }
class Ob : Sh by lazy({ object : Sh { @Composable @RemoteComposable fun i() = LocalDensity } }).value
