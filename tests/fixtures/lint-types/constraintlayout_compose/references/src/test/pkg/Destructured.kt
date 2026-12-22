package test.pkg.destructured

import androidx.constraintlayout.compose.ConstraintSetScope

data class Both(val id: String, val any: Any)

class Written(val text: String) {
    operator fun component1(): String = text
    operator fun component2(): Any = text
}

open class Base {
    open operator fun component1(): Any = 1
    open operator fun component2(): Any = 1
}

class Derived : Base() {
    override operator fun component1(): String = "a"
}

class Extended

operator fun Extended.component1(): String = "a"

operator fun Extended.component2(): Any = 1

fun <T> pair(t: T): Pair<T, T> = t to t

// The type of a destructured variable is what its `componentN` returns.
fun ConstraintSetScope.components(both: Both, written: Written, base: Base, any: Any, nullable: Pair<String, Any>?, map: Map<String, Any>) {
    val (a1, a2) = "a" to 1
    val (b1, c1) = createRefsFor(a1)
    val (b2, c2) = createRefsFor(a2)
    val (a3, a4) = both
    val (b3, c3) = createRefsFor(a3)
    val (b4, c4) = createRefsFor(a4)
    val (a5, a6) = written
    val (b5, c5) = createRefsFor(a5)
    val (b6, c6) = createRefsFor(a6)
    val (a7, a8) = Extended()
    val (b7, c7) = createRefsFor(a7)
    val (b8, c8) = createRefsFor(a8)
    val (a9: Any, a10: Any) = "a" to "b"
    val (b9, c9) = createRefsFor(a9)
    val (_, a11) = 1 to "b"
    val (b11, c11) = createRefsFor(a11)
    val (_, a12) = "b" to 1
    val (b12, c12) = createRefsFor(a12)
    var (a13, a14) = Pair<Any, Any>("a", "b")
    val (b13, c13) = createRefsFor(a13)
    a14 = "a"
    val (b14, c14) = createRefsFor(a14)
    val (a15, a16) = pair("a")
    val (b15, c15) = createRefsFor(a15)
    val (a17, a18) = pair<Any>("a")
    val (b17, c17) = createRefsFor(a17)
    val (a19, a20) = base
    val (b19, c19) = createRefsFor(a19)
    if (base is Derived) {
        val (a21, a22) = base
        val (b21, c21) = createRefsFor(a21)
        val (b22, c22) = createRefsFor(a22)
    }
    if (any is Pair<*, *>) {
        val (a23, a24) = any
        val (b23, c23) = createRefsFor(a23)
        if (a24 is String) {
            val (b24, c24) = createRefsFor(a24)
        }
    }
    if (nullable != null) {
        val (a25, a26) = nullable
        val (b25, c25) = createRefsFor(a25)
        val (b26, c26) = createRefsFor(a26)
    }
    val (a27, a28) = nullable ?: return
    val (b27, c27) = createRefsFor(a27)
    val (b28, c28) = createRefsFor(a28)
    val (a29, a30) = map.entries.first()
    val (b29, c29) = createRefsFor(a29)
    val (b30, c30) = createRefsFor(a30)
    val (a31, a32) = Triple("a", "b", 1)
    val (b31, c31) = createRefsFor(a31, a32, "c")
    val (a33, a34) = if (any == 1) "a" to "b" else 1 to 2
    val (b33, c33) = createRefsFor(a33)
    val (a35, a36) = run { "a" to 1 }
    val (b35, c35) = createRefsFor(a35)
    val (b36, c36) = createRefsFor(a36)
    val (a37, a38) = withIndex()
    val (b37, c37) = createRefsFor(a37)
    val (b38, c38) = createRefsFor(a38)
}

fun withIndex() = IndexedValue(1, "a")

// The references are no strings.
fun ConstraintSetScope.references() {
    val (a, b) = createRefsFor("a", "b")
    val (c, d) = createRefsFor(a)
    val (e, f) = createRefsFor(a.id)
    val (g, h) = createRefsFor(a.id as String)
}
