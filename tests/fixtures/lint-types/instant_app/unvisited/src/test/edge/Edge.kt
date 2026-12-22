package test.edge

import android.app.Activity
import com.google.android.gms.instantapps.InstantApps

lateinit var act: Activity
interface Face
class Impl(val b: Boolean) : Face
open class Plain(b: Boolean)
@JvmInline value class Id(val n: Int)

class H1 @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(d: Boolean = InstantApps.showInstallPrompt(act, null, 12, null)) : Plain(InstantApps.showInstallPrompt(act, null, 12, null)) {
    val x = InstantApps.showInstallPrompt(act, null, 13, null)
    constructor(n: Int) : this(InstantApps.showInstallPrompt(act, null, 14, null))
}
class H2 @JvmSynthetic constructor(d: Boolean = InstantApps.showInstallPrompt(act, null, 16, null)) : Plain(InstantApps.showInstallPrompt(act, null, 16, null)) {
    @JvmSynthetic constructor(n: Int) : this(InstantApps.showInstallPrompt(act, null, 17, null))
    init { InstantApps.showInstallPrompt(act, null, 18, null) }
}
class H3 @Deprecated("x") constructor(d: Boolean) { init { InstantApps.showInstallPrompt(act, null, 20, null) } }
class H4 @Deprecated("x", level = DeprecationLevel.ERROR) constructor(d: Boolean) { init { InstantApps.showInstallPrompt(act, null, 21, null) } }
class H5 @PublishedApi internal constructor(d: Boolean) { init { InstantApps.showInstallPrompt(act, null, 22, null) } }
class H6 @Throws(Exception::class) constructor(d: Boolean) { init { InstantApps.showInstallPrompt(act, null, 23, null) } }

class Acc {
    val a @JvmSynthetic get() = InstantApps.showInstallPrompt(act, null, 26, null)
    var b: Boolean
        get() = InstantApps.showInstallPrompt(act, null, 28, null)
        @JvmSynthetic set(v) { InstantApps.showInstallPrompt(act, null, 29, null) }
    @set:JvmSynthetic var c: Boolean
        get() = InstantApps.showInstallPrompt(act, null, 31, null)
        set(v) { InstantApps.showInstallPrompt(act, null, 32, null) }
    inline val d get() = InstantApps.showInstallPrompt(act, null, 33, null)
    inline val <reified T> T.e get() = InstantApps.showInstallPrompt(act, null, 34, null)
    val <T> T.f get() = InstantApps.showInstallPrompt(act, null, 35, null)
    @PublishedApi internal val g get() = InstantApps.showInstallPrompt(act, null, 36, null)
    val h @JvmName("hh") get() = InstantApps.showInstallPrompt(act, null, 37, null)
    @get:Deprecated("x", level = DeprecationLevel.HIDDEN) val i get() = InstantApps.showInstallPrompt(act, null, 38, null)
    val j inline get() = InstantApps.showInstallPrompt(act, null, 39, null)
    @JvmSynthetic val k = InstantApps.showInstallPrompt(act, null, 40, null)
    @field:JvmSynthetic val l = InstantApps.showInstallPrompt(act, null, 41, null)
    @get:JvmSynthetic val m = InstantApps.showInstallPrompt(act, null, 42, null)
    @get:JvmSynthetic val n by lazy { InstantApps.showInstallPrompt(act, null, 43, null) }
    @get:JvmSynthetic private val o = InstantApps.showInstallPrompt(act, null, 44, null)
    inline fun <reified T> p() = InstantApps.showInstallPrompt(act, null, 45, null)
    internal inline fun q(f: () -> Unit) = InstantApps.showInstallPrompt(act, null, 46, null)
    @PublishedApi internal fun r() = InstantApps.showInstallPrompt(act, null, 47, null)
    @JvmName("ss") fun s() = InstantApps.showInstallPrompt(act, null, 48, null)
}
inline val <reified T> T.top1 get() = InstantApps.showInstallPrompt(act, null, 50, null)
@get:JvmSynthetic val top2 get() = InstantApps.showInstallPrompt(act, null, 51, null)
@JvmSynthetic val top3 = InstantApps.showInstallPrompt(act, null, 52, null)
@get:JvmSynthetic val top4 = InstantApps.showInstallPrompt(act, null, 53, null)

interface Ip {
    private val a get() = InstantApps.showInstallPrompt(act, null, 56, null)
    private fun b() = InstantApps.showInstallPrompt(act, null, 57, null)
    val c: Boolean get() = InstantApps.showInstallPrompt(act, null, 58, null)
    @JvmSynthetic fun d() = InstantApps.showInstallPrompt(act, null, 59, null)
    class N { init { InstantApps.showInstallPrompt(act, null, 60, null) } }
    object O { init { InstantApps.showInstallPrompt(act, null, 61, null) } }
}
annotation class Anno { class N { init { InstantApps.showInstallPrompt(act, null, 63, null) } } }

object Obj : Plain(InstantApps.showInstallPrompt(act, null, 65, null)) { object In { init { InstantApps.showInstallPrompt(act, null, 65, null) } } }
class Com { companion object : Plain(InstantApps.showInstallPrompt(act, null, 66, null)) }
fun objects() {
    object : Plain(InstantApps.showInstallPrompt(act, null, 68, null)) {}
    object : Face by Impl(InstantApps.showInstallPrompt(act, null, 69, null)) {}
    object : Face {
        val a = InstantApps.showInstallPrompt(act, null, 71, null)
        val b get() = InstantApps.showInstallPrompt(act, null, 72, null)
        val c by lazy { InstantApps.showInstallPrompt(act, null, 73, null) }
        init { InstantApps.showInstallPrompt(act, null, 74, null) }
        inner class D { init { InstantApps.showInstallPrompt(act, null, 75, null) }; fun f() = InstantApps.showInstallPrompt(act, null, 75, null) }
        fun f() { object : Face { inner class D { fun f() = InstantApps.showInstallPrompt(act, null, 76, null) } } }
    }
    class Loc(b: Boolean = InstantApps.showInstallPrompt(act, null, 78, null)) : Plain(b), Face by Impl(InstantApps.showInstallPrompt(act, null, 78, null)) {
        inner class D { init { InstantApps.showInstallPrompt(act, null, 79, null) }; fun f() = InstantApps.showInstallPrompt(act, null, 79, null) }
        constructor(n: Int) : this(InstantApps.showInstallPrompt(act, null, 80, null)) { InstantApps.showInstallPrompt(act, null, 80, null) }
        val a get() = InstantApps.showInstallPrompt(act, null, 81, null)
        val b = InstantApps.showInstallPrompt(act, null, 82, null)
        val c by lazy { InstantApps.showInstallPrompt(act, null, 83, null) }
    }
}
val propObj = object : Face {
    init { InstantApps.showInstallPrompt(act, null, 87, null) }
    val a = InstantApps.showInstallPrompt(act, null, 88, null)
    val b get() = InstantApps.showInstallPrompt(act, null, 89, null)
    fun f() = InstantApps.showInstallPrompt(act, null, 90, null)
    inner class D { fun f() = InstantApps.showInstallPrompt(act, null, 91, null) }
}
private val privObj = object : Face { fun f() = InstantApps.showInstallPrompt(act, null, 93, null); class D }
@JvmInline value class Vc(val b: Boolean) {
    var x: Boolean
        get() = InstantApps.showInstallPrompt(act, null, 96, null)
        set(v) { InstantApps.showInstallPrompt(act, null, 97, null) }
    companion object { val y get() = InstantApps.showInstallPrompt(act, null, 98, null); fun f() = InstantApps.showInstallPrompt(act, null, 98, null) }
    fun f() { class L { init { InstantApps.showInstallPrompt(act, null, 99, null) }; val z get() = InstantApps.showInstallPrompt(act, null, 99, null) } }
    @JvmSynthetic fun g() = InstantApps.showInstallPrompt(act, null, 100, null)
    object O { val z get() = InstantApps.showInstallPrompt(act, null, 101, null) }
}
@JvmInline value class Vi(private val b: Boolean) : Face by Impl(InstantApps.showInstallPrompt(act, null, 103, null))
