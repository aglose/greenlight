package test.pkg.overloads

import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*

open class P { open operator fun component1(): Any = 1; open operator fun component2(): Any = "a" }
class Q : P() { override operator fun component1(): ConstrainedLayoutReference = TODO(); override operator fun component2(): String = "a" }
class G<T>(val t: T) { operator fun component1(): T = t; operator fun <R> component2(): R = TODO(); operator fun component3(): T? = t }
class Shadowing(val a: Any, val b: String) { operator fun component1(): String = b; operator fun component2(): Any = a }
interface HasMember { operator fun component1(): String }
operator fun HasMember.component2(): Any = 1
operator fun <T> G<T>.component4(): String = "a"
@JvmName("j") operator fun P.component3(): String = "a"

fun f(set: Any, x: Int = 0, block: ConstraintSetScope.() -> Unit) {}
fun f(x: Int = 0, y: String, block: Other.() -> Unit) {}
fun h(x: Int, vararg y: Int, block: ConstraintSetScope.() -> Unit) {}
fun h(x: Int, y: String, z: Int = 1, block: Other.() -> Unit) {}
fun k(a: Int = 1, block: Other.() -> Unit, b: Int = 1) {}
fun k(a: Int, b: Int, block: ConstraintSetScope.() -> Unit) {}
class Other { fun createRefsFor(vararg a: Any): Pair<Any, Any> = 1 to 1 }

fun ConstraintSetScope.components(p: P, q: Q, gs: G<String>, ga: G<Any>, gr: G<ConstrainedLayoutReference>, s: Shadowing, m: HasMember, r: ConstrainedLayoutReference, any: Any) {
    val (p1, p2, p3) = p
    val (q1, q2) = q
    val (g1, g3, g4, g5) = gs
    val (a1) = ga
    val (r1) = gr
    val (s1, s2) = s
    val (m1, m2) = m
    run { val (a, b) = createRefsFor(p1) }
    run { val (a, b) = createRefsFor(p2) }
    run { val (a, b) = createRefsFor(p3) }
    run { val (a, b) = createRefsFor(q2) }
    run { val (a, b) = createRefsFor(g1) }
    run { val (a, b) = createRefsFor(g4!!) }
    run { val (a, b) = createRefsFor(g5) }
    run { val (a, b) = createRefsFor(a1) }
    run { val (a, b) = createRefsFor(s1) }
    run { val (a, b) = createRefsFor(s2) }
    run { val (a, b) = createRefsFor(m1) }
    run { val (a, b) = createRefsFor(m2) }
    if (p is Q) {
        val (c1, c2) = p
        run { val (a, b) = createRefsFor(c2) }
        createHorizontalChain(c1, r)
        constrain(r) { end.linkTo(parent.end, 8.dp); Unit }
        Unit
    }
    if (p1 is ConstrainedLayoutReference) {
        createHorizontalChain(p1, r)
        constrain(r) { start.linkTo(p1.end, 8.dp); Unit }
        Unit
    }
    run { createHorizontalChain(q1, r1, r); constrain(q1) { end.linkTo(r1.start, 8.dp); Unit }; constrain(r1) { start.linkTo(q1.end, 8.dp); end.linkTo(r.start, 8.dp); Unit }; Unit }
    val (n1, n2) = (any as? Q) ?: return
    run { createHorizontalChain(n1, r); constrain(n1) { end.linkTo(r.start, 8.dp); Unit }; Unit }
    var (v1, v2) = q
    v2 = "b"
    run { val (a, b) = createRefsFor(v2) }
    v1 = r
    run { createHorizontalChain(v1, r); constrain(v1) { end.linkTo(r.start, 8.dp); Unit }; Unit }
    val (t1, t2) = createRefs2()
    run { createHorizontalChain(t1, r); constrain(t1) { end.linkTo(r.start, 8.dp); Unit }; Unit }
}
fun ConstraintSetScope.createRefs2() = createRefsFor("a", "b")

fun overloads(any: Any) {
    f(set = any) { val (a, b) = createRefsFor("a") }
    f(y = "a") { val (a, b) = createRefsFor("a") }
    f(x = 1, y = "a") { val (a, b) = createRefsFor("a") }
    f(x = 1, set = "a") { val (a, b) = createRefsFor("a") }
    f(1, y = "a") { val (a, b) = createRefsFor("a") }
    f("a", x = 1) { val (a, b) = createRefsFor("a") }
    f(1, "a") { val (a, b) = createRefsFor("a") }
    f(any, 1) { val (a, b) = createRefsFor("a") }
    h(1) { val (a, b) = createRefsFor("a") }
    h(1, 2, 3) { val (a, b) = createRefsFor("a") }
    h(1, "a") { val (a, b) = createRefsFor("a") }
    h(x = 1, 2) { val (a, b) = createRefsFor("a") }
    h(x = 1, "a") { val (a, b) = createRefsFor("a") }
    h(x = 1, y = "a") { val (a, b) = createRefsFor("a") }
    h(x = 1, y = intArrayOf(1)) { val (a, b) = createRefsFor("a") }
    k(1, { val (a, b) = createRefsFor("a") })
    k(block = { val (a, b) = createRefsFor("a") })
    k(b = 1, a = 1) { val (a, b) = createRefsFor("a") }
    k(1, 2) { val (a, b) = createRefsFor("a") }
}
