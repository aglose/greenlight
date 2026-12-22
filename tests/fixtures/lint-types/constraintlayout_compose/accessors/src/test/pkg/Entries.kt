package test.pkg.entries

import androidx.constraintlayout.compose.ConstraintSetScope

val scope: ConstraintSetScope get() = TODO()
open class Open(val any: Any? = null)

enum class E(val i: Any? = null) {
    A(run { val (a, b) = scope.createRefsFor("a"); 1 }) {
        init { val (a, b) = scope.createRefsFor("a") }
        val p = run { val (a, b) = scope.createRefsFor("a"); 1 }
        val g: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
        override fun f() { val (a, b) = scope.createRefsFor("a") }
        inner class K { fun g() { val (a, b) = scope.createRefsFor("a") } }
        fun h() { class L { fun g() { val (a, b) = scope.createRefsFor("a") } }; object { fun g() { val (a, b) = scope.createRefsFor("a") } } }
    };
    open fun f() {}
}

class HiddenConstructor @JvmSynthetic constructor(val x: Any? = run { val (a, b) = scope.createRefsFor("a"); 1 }) : Open(run { val (a, b) = scope.createRefsFor("a"); 1 }) {
    init { val (a, b) = scope.createRefsFor("a") }
    val p = run { val (a, b) = scope.createRefsFor("a"); 1 }
    @JvmSynthetic constructor(i: Int, j: Int) : this(i) { val (a, b) = scope.createRefsFor("a") }
    constructor(i: Int, j: Int, k: Int) : this(i) { val (a, b) = scope.createRefsFor("a") }
    @JvmSynthetic fun f() { val (a, b) = scope.createRefsFor("a") }
}

class PrivateConstructor private constructor(val x: Any? = run { val (a, b) = scope.createRefsFor("a"); 1 }) {
    init { val (a, b) = scope.createRefsFor("a") }
    @SinceKotlin("99.0") constructor(i: Int, j: Int) : this(i) { val (a, b) = scope.createRefsFor("a") }
}

class SinceConstructor @SinceKotlin("99.0") constructor(val x: Any? = run { val (a, b) = scope.createRefsFor("a"); 1 }) {
    init { val (a, b) = scope.createRefsFor("a") }
    @SinceKotlin("99.0") val p = run { val (a, b) = scope.createRefsFor("a"); 1 }
    @SinceKotlin("99.0") val q by lazy { val (a, b) = scope.createRefsFor("a"); 1 }
}

@SinceKotlin("99.0") class SinceClass { init { val (a, b) = scope.createRefsFor("a") }
    fun f() { val (a, b) = scope.createRefsFor("a") } }

annotation class Ann(val x: String = "a") { class In { fun f() { val (a, b) = scope.createRefsFor("a") } } }

object O : Open(run { val (a, b) = scope.createRefsFor("a"); 1 }) { init { val (a, b) = scope.createRefsFor("a") } }

interface I { val x: Any get() = run { val (a, b) = scope.createRefsFor("a"); 1 }
    object In { init { val (a, b) = scope.createRefsFor("a") } }
    companion object { init { val (a, b) = scope.createRefsFor("a") } } }

class ByDelegate(d: Any? = null) : Comparable<Any> by (run { val (a, b) = scope.createRefsFor("a"); TODO() }) {
    companion object { @JvmStatic val s: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
        @JvmField val f = run { val (a, b) = scope.createRefsFor("a"); 1 }
        @JvmStatic var v: Any get() { val (a, b) = scope.createRefsFor("a"); return 1 }
            set(value) { val (a, b) = scope.createRefsFor("a") } }
}

data class D(val x: Any? = run { val (a, b) = scope.createRefsFor("a"); 1 }, var y: Any = run { val (a, b) = scope.createRefsFor("a"); 1 }) { lateinit var z: Any }
class NoVal(x: Any? = run { val (a, b) = scope.createRefsFor("a"); 1 }) { val y = x }
typealias T = Open
fun main(args: Array<String>) { val (a, b) = scope.createRefsFor("a") }
external fun ext(x: Any = run { val (a, b) = scope.createRefsFor("a"); 1 })
abstract class Q { abstract fun f(x: Any = run { val (a, b) = scope.createRefsFor("a"); 1 }); @Throws(Exception::class) protected abstract val i: Int }
fun <T> generic(t: T, f: (T) -> Unit = { val (a, b) = scope.createRefsFor("a") }) where T : Any { val (a, b) = scope.createRefsFor("a") }
