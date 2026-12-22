package test.pkg

import android.app.Activity
import com.google.android.gms.instantapps.InstantApps

lateinit var act: Activity
fun p(n: Int = 0) = InstantApps.showInstallPrompt(act, null, n, null)
interface Face
class Impl(val b: Boolean) : Face

enum class Zone(val b: Boolean = InstantApps.showInstallPrompt(act, null, 10, null)) {
    A {
        init { InstantApps.showInstallPrompt(act, null, 12, null) }
        val x = InstantApps.showInstallPrompt(act, null, 13, null)
        val g get() = InstantApps.showInstallPrompt(act, null, 14, null)
        val l by lazy { InstantApps.showInstallPrompt(act, null, 15, null) }
        fun f(b: Boolean = InstantApps.showInstallPrompt(act, null, 16, null)) = b
        inner class In { init { InstantApps.showInstallPrompt(act, null, 17, null) } }
        val o = object : Runnable {
            init { InstantApps.showInstallPrompt(act, null, 19, null) }
            override fun run() { InstantApps.showInstallPrompt(act, null, 20, null) }
        }
    };
    init { InstantApps.showInstallPrompt(act, null, 23, null) }
    constructor(n: Int) : this(InstantApps.showInstallPrompt(act, null, n, null))
    companion object { init { InstantApps.showInstallPrompt(act, null, 25, null) } }
}

class ByDelegate(a: Activity) : Face by Impl(InstantApps.showInstallPrompt(a, null, 28, null)) {
    val x: Boolean by lazy(InstantApps.showInstallPrompt(a, null, 29, null)) { true }
}

object ByObject : Face by Impl(InstantApps.showInstallPrompt(act, null, 32, null)), Runnable by Runnable({ InstantApps.showInstallPrompt(act, null, 32, null) }) {
    init { InstantApps.showInstallPrompt(act, null, 33, null) }
}

class Secondary {
    init { InstantApps.showInstallPrompt(act, null, 37, null) }
    val prop = InstantApps.showInstallPrompt(act, null, 38, null)
    constructor(b: Boolean) { InstantApps.showInstallPrompt(act, null, 39, null) }
    constructor(n: Int) : this(InstantApps.showInstallPrompt(act, null, 40, null)) { InstantApps.showInstallPrompt(act, null, n, null) }
    constructor(n: String, b: Boolean = InstantApps.showInstallPrompt(act, null, 41, null)) : this(b) {}
}

@JvmInline
value class Val(val b: Boolean) {
    init { InstantApps.showInstallPrompt(act, null, 46, null) }
    constructor(n: Int) : this(InstantApps.showInstallPrompt(act, null, n, null))
    fun f() = InstantApps.showInstallPrompt(act, null, 48, null)
    val g get() = InstantApps.showInstallPrompt(act, null, 49, null)
}

interface WithDefault {
    val g get() = InstantApps.showInstallPrompt(act, null, 53, null)
    fun f(b: Boolean = InstantApps.showInstallPrompt(act, null, 54, null)): Boolean
    fun d() = InstantApps.showInstallPrompt(act, null, 55, null)
    companion object { val x = InstantApps.showInstallPrompt(act, null, 56, null) }
}

data class Dat(val b: Boolean = InstantApps.showInstallPrompt(act, null, 59, null)) {
    init { InstantApps.showInstallPrompt(act, null, 60, null) }
}

data object DatObj {
    init { InstantApps.showInstallPrompt(act, null, 64, null) }
}

sealed class Sea(b: Boolean) {
    class One : Sea(InstantApps.showInstallPrompt(act, null, 68, null))
    data object Two : Sea(InstantApps.showInstallPrompt(act, null, 69, null))
    class Three : Sea {
        constructor() : super(InstantApps.showInstallPrompt(act, null, 71, null))
    }
}

fun interface Sam { fun f(): Boolean }

@Deprecated("x", level = DeprecationLevel.HIDDEN)
fun hid(b: Boolean = InstantApps.showInstallPrompt(act, null, 78, null)) = InstantApps.showInstallPrompt(act, null, 78, null)

@Deprecated("x", level = DeprecationLevel.HIDDEN)
class HidClass { fun f() = InstantApps.showInstallPrompt(act, null, 81, null) }

@Deprecated("x", level = DeprecationLevel.HIDDEN)
val hidProp get() = InstantApps.showInstallPrompt(act, null, 84, null)

@JvmSynthetic internal fun synth(v: Val) = InstantApps.showInstallPrompt(act, null, 86, null)

fun body(n: Any, a: Activity?) {
    val s = Sam { InstantApps.showInstallPrompt(act, null, 89, null) }
    when (n) {
        is String if InstantApps.showInstallPrompt(act, null, 91, null) -> println(s)
        in listOf(InstantApps.showInstallPrompt(act, null, 92, null)) -> {}
        else -> {}
    }
    do { println(n) } while (InstantApps.showInstallPrompt(act, null, 95, null))
    for (i in listOf(InstantApps.showInstallPrompt(act, null, 96, null))) println(i)
    val x by lazy { InstantApps.showInstallPrompt(act, null, 97, null) }
    val (q, w) = InstantApps.showInstallPrompt(act, null, 98, null) to x
    try { println(q) } finally { InstantApps.showInstallPrompt(act, null, 99, null) }
    (InstantApps.showInstallPrompt(act, null, 100, null))
    (InstantApps.showInstallPrompt(act, null, 101, null)).toString()
    InstantApps.showInstallPrompt(act, null, 102, null).toString().length
    run { return@run InstantApps.showInstallPrompt(act, null, 103, null) }
    arrayOf(1)[if (InstantApps.showInstallPrompt(act, null, 104, null)) 0 else 1]
    val r = InstantApps.showInstallPrompt(act, null, 105, null)::toString
    val z = InstantApps.showInstallPrompt(act, null, 106, null) as Any is Boolean
    if (w && !InstantApps.showInstallPrompt(act, null, 107, null) || r() == "$z") throw Exception("${InstantApps.showInstallPrompt(act, null, 107, null)}")
    fun nested(b: Boolean = InstantApps.showInstallPrompt(act, null, 108, null)): Boolean { return InstantApps.showInstallPrompt(act, null, 108, null) }
    val anon = fun(): Boolean { return InstantApps.showInstallPrompt(act, null, 109, null) }
    val m = "a" to InstantApps.showInstallPrompt(act, null, 110, null)
    println(nested() && anon() && m.second)
    InstantApps.showInstallPrompt(a ?: return, null, 112, null)
    InstantApps.showInstallPrompt(act, null, if (InstantApps.showInstallPrompt(act, null, 113, null)) 1 else 0, null)
    contract(1) { InstantApps.showInstallPrompt(act, null, 114, null) }
    if (false) InstantApps.showInstallPrompt(act, null, 115, null)
    return
    InstantApps.showInstallPrompt(act, null, 117, null)
}

inline fun contract(n: Int, crossinline f: () -> Boolean) = f().toString() + n

class Late {
    lateinit var s: String
    var set: Boolean = false
        set(v) { field = InstantApps.showInstallPrompt(act, null, 125, null) && v }
    val String.ext get() = InstantApps.showInstallPrompt(act, null, 126, null)
    tailrec fun t(n: Int): Boolean = if (InstantApps.showInstallPrompt(act, null, 127, null)) true else t(n - 1)
    operator fun invoke() = InstantApps.showInstallPrompt(act, null, 128, null)
    suspend fun sus() = InstantApps.showInstallPrompt(act, null, 129, null)
    external fun ext(b: Boolean): Boolean
    init { fun loc() = InstantApps.showInstallPrompt(act, null, 131, null); loc() }
    @JvmField val jf = InstantApps.showInstallPrompt(act, null, 132, null)
    private val pv = InstantApps.showInstallPrompt(act, null, 133, null)
    @Suppress("x") private val pw = @Suppress("y") InstantApps.showInstallPrompt(act, null, 134, null)
}

annotation class Ann { companion object { val x = InstantApps.showInstallPrompt(act, null, 137, null) } }

context(a: Activity)
fun ctxFun() = InstantApps.showInstallPrompt(a, null, 140, null)
