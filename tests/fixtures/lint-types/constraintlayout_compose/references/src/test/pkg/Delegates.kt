package test.pkg.delegates

import androidx.constraintlayout.compose.ConstraintSetScope
import kotlin.properties.Delegates
import kotlin.reflect.KProperty

// A delegated property's type is what `getValue` returns.
operator fun Int.getValue(a: Any?, b: KProperty<*>): String = "a"

operator fun CharSequence.getValue(a: Any?, b: KProperty<*>): Any = this

class Own<T>(val t: T) {
    operator fun getValue(a: Any?, b: KProperty<*>): T = t
}

fun ConstraintSetScope.delegates(map: Map<String, String>, anyMap: Map<String, Any>) {
    val string by 1
    val (a, b) = createRefsFor(string)
    val any by "a"
    val (c, d) = createRefsFor(any)
    val lazily by lazy { "a" }
    val (e, f) = createRefsFor(lazily)
    val inMap by map
    val (g, h) = createRefsFor(inMap)
    val inAnyMap by anyMap
    val (i, j) = createRefsFor(inAnyMap)
    val typed: String by anyMap
    val (k, l) = createRefsFor(typed)
    val typedAny: Any by map
    val (m, n) = createRefsFor(typedAny)
    var observed by Delegates.observable("a") { _, _, _ -> }
    val (o, p) = createRefsFor(observed)
    val own by Own("a")
    val (q, r) = createRefsFor(own)
    val ownAny by Own<Any>("a")
    val (s, t) = createRefsFor(ownAny)
    val (u, v) = createRefsFor(lazily.trim())
    val (w, x) = createRefsFor("$any")
    val copy = lazily
    val (y, z) = createRefsFor(copy)
}

class Properties {
    val lazily by lazy { "a" }
    val any: Any by lazy { "a" }
    val own by Own("a")

    fun ConstraintSetScope.uses() {
        val (a, b) = createRefsFor(lazily)
        val (c, d) = createRefsFor(any)
        val (e, f) = createRefsFor(own)
        val (g, h) = createRefsFor(this@Properties.lazily)
    }
}
