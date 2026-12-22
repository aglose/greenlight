package test.pkg.generics

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.constraintlayout.compose.*
import java.util.function.Supplier
import java.util.concurrent.Callable

class Box2<T>(var value: T) { fun get(): T = value; fun <R> to(f: (T) -> R): R = f(value); operator fun component1(): T = value; operator fun component2(): String = "" }
class Sink<in T> { fun put(t: T) {}; fun name(): String = "" }
class Src<out T>(val value: T) { fun or(o: @UnsafeVariance T): T = value }
open class Node<T : Any> { open val child: T get() = TODO(); open fun find(k: String): T? = null }
class StrNode : Node<String>() { override fun find(k: String): String = k }
class AnyNode : Node<Any>()
class RefNode : Node<ConstrainedLayoutReference>()
typealias Mapped<V> = Map<String, V>
typealias Rev<A, B> = Map<B, A>
fun <T> id(t: T): T = t
fun <T> pick(a: T, b: T): T = a
fun <T : Any> nn(t: T?): T = t!!
fun <A, B> first(p: Pair<A, B>): A = p.first
fun <T, R> conv(t: T, f: (T) -> R): R = f(t)
fun <T> both(f: () -> T, g: () -> T): T = f()
fun <T> choose(vararg t: T): T = t[0]
fun <K> key(m: Map<K, *>): K = m.keys.first()
inline fun <reified T> cast(a: Any): T = a as T
fun over(a: Any): Any = a
fun over(a: String): String = a
fun over2(a: Any, b: Int = 0): String = ""
fun over2(a: String): Any = a
fun opt(a: String = "", b: Any = ""): Any = a
fun opt(b: Any): String = ""

fun ConstraintSetScope.f(bi: Box2<in String>, bo: Box2<out String>, bs: Box2<*>, b: Box2<String>, bn: Box2<String?>, ba: Box2<Any>, s: Src<String>, sa: Src<Any>, sk: Sink<Any>, m: Mapped<Int>, r: Rev<Int, String>, r2: Rev<String, Int>, sup: Supplier<String>, sua: Supplier<out Any>, ca: Callable<in String>, any: Any, n: StrNode, an: AnyNode, ml: MutableList<in String>, cmp: Comparator<in String>, c: ConstrainedLayoutReference, rn: RefNode, lr: LayoutReference, bri: Box2<in ConstrainedLayoutReference>) {
    run { val (x, y) = createRefsFor(bi.value!!) }
    run { val (x, y) = createRefsFor(bi.get()!!) }
    run { val (x, y) = createRefsFor(bi.to { it }!!) }
    run { val (p, q) = bi; val (x, y) = createRefsFor(p!!) }
    run { val (p, q) = bi; val (x, y) = createRefsFor(q) }
    run { val (x, y) = createRefsFor(bo.value) }
    run { val (x, y) = createRefsFor(bs.value!!) }
    run { val (x, y) = createRefsFor(b.value) }
    run { val (x, y) = createRefsFor(b.to { it }) }
    run { val (x, y) = createRefsFor(b.to { it.length }) }
    run { val (x, y) = createRefsFor(bn.value!!) }
    run { val (x, y) = createRefsFor(bn.value ?: "a") }
    run { val (x, y) = createRefsFor(bn.value ?: any) }
    run { val (x, y) = createRefsFor(ba.value) }
    run { val (x, y) = createRefsFor(s.value) }
    run { val (x, y) = createRefsFor(s.or("b")) }
    run { val (x, y) = createRefsFor(sa.or("b")) }
    run { val (x, y) = createRefsFor(sk.name()) }
    run { val (x, y) = createRefsFor(m.keys.first()) }
    run { val (x, y) = createRefsFor(m.values.first()) }
    run { val (x, y) = createRefsFor(r.keys.first()) }
    run { val (x, y) = createRefsFor(r2.keys.first()) }
    run { val (x, y) = createRefsFor(sup.get()) }
    run { val (x, y) = createRefsFor(sua.get()) }
    run { val (x, y) = createRefsFor(ca.call()!!) }
    run { val (x, y) = createRefsFor(ml[0]!!) }
    run { val (x, y) = createRefsFor(ml.first()!!) }
    run { val (x, y) = createRefsFor(n.child) }
    run { val (x, y) = createRefsFor(n.find("a")) }
    run { val (x, y) = createRefsFor(an.child) }
    run { val (x, y) = createRefsFor(an.find("a")!!) }
    run { val (x, y) = createRefsFor(id("a")) }
    run { val (x, y) = createRefsFor(id<Any>("a")) }
    run { val (x, y) = createRefsFor(pick("a", "b")) }
    run { val (x, y) = createRefsFor(pick("a", 1)) }
    run { val (x, y) = createRefsFor(pick("a", any)) }
    run { val (x, y) = createRefsFor(pick("a", TODO())) }
    run { val (x, y) = createRefsFor(nn("a")) }
    run { val (x, y) = createRefsFor(first("a" to 1)) }
    run { val (x, y) = createRefsFor(first(1 to "a")) }
    run { val (x, y) = createRefsFor(conv(1) { "a" }) }
    run { val (x, y) = createRefsFor(conv("a") { it.length }) }
    run { val (x, y) = createRefsFor(conv(1) { if (it > 1) "a" else 1 }) }
    run { val (x, y) = createRefsFor(both({ "a" }, { 1 })) }
    run { val (x, y) = createRefsFor(both({ "a" }, { "b" })) }
    run { val (x, y) = createRefsFor(choose("a", 1)) }
    run { val (x, y) = createRefsFor(choose("a", "b")) }
    run { val (x, y) = createRefsFor(key(m)) }
    run { val (x, y) = createRefsFor(cast<String>(any)) }
    run { val (x, y) = createRefsFor(cast<Any>("a")) }
    run { val (x, y) = createRefsFor(over("a")) }
    run { val (x, y) = createRefsFor(over(any)) }
    run { val (x, y) = createRefsFor(over(if (any == 1) "a" else 1)) }
    run { val (x, y) = createRefsFor(over2("a")) }
    run { val (x, y) = createRefsFor(over2(any)) }
    run { val (x, y) = createRefsFor(over2("a", 1)) }
    run { val (x, y) = createRefsFor(opt("a")) }
    run { val (x, y) = createRefsFor(opt(b = "a")) }
    run { val (x, y) = createRefsFor(opt(a = "a")) }
    run { val (x, y) = createRefsFor(opt()) }
    run { if (any is String) { val (x, y) = createRefsFor(over(any)) } }
    run { if (any is String) { val (x, y) = createRefsFor(id(any)) } }
    run { val z = any as String; val (x, y) = createRefsFor(any, z) }
    run { var z: Any = "a"; val (x, y) = createRefsFor(z); z = 1; val (p, q) = createRefsFor(z) }
    run { var z: Any = 1; z = "a"; val (x, y) = createRefsFor(z); listOf(1).forEach { z = 2 }; val (p, q) = createRefsFor(z) }
    run { var z: Any = "a"; val f = { z = 1 }; f(); val (p, q) = createRefsFor(z) }
    run { var z: Any = "a"; while (any == 1) { val (p, q) = createRefsFor(z); z = 1 } }
    run { var z: Any = "a"; if (any == 1) z = 1; val (p, q) = createRefsFor(z) }
    run { var z: Any = "a"; try { z = 1 } catch (e: Exception) { }; val (p, q) = createRefsFor(z) }
    run { val z: Any = "a"; val (p, q) = createRefsFor(z) }
    run { val z: Any; if (any == 1) z = "a" else z = "b"; val (p, q) = createRefsFor(z) }
    run { val z: Any = "a"; class L { fun f() { val (p, q) = createRefsFor(z) } } }
    run { val z: CharSequence = "a"; val (p, q) = createRefsFor(z) }
    run { val z: String? = "a"; val (p, q) = createRefsFor(z) }
    run { createHorizontalChain(rn.child, c); constrain(c) { start.linkTo(rn.child.end, 1.dp); start.linkTo(child.end, 1.dp); end.linkTo(parent.end, 1.dp); Unit }; Unit }
    run { val (p, q) = bri; createHorizontalChain(p as LayoutReference, c); constrain(c) { start.linkTo(parent.start, 1.dp); Unit }; Unit }
    run { createHorizontalChain(bri.value as LayoutReference, c); constrain(c) { start.linkTo(parent.start, 1.dp); Unit }; Unit }
    run { val z: Any = c; if (z is LayoutReference) { createHorizontalChain(z, c); constrain(c) { start.linkTo(z.end, 1.dp); Unit }; Unit } }
    run { val z: Any = lr; if (z is LayoutReference) { createHorizontalChain(z, c); constrain(c) { start.linkTo(z.end, 1.dp); start.linkTo(parent.start, 1.dp); Unit }; Unit } }
    run { val z = if (any == 1) c else lr; createHorizontalChain(z, c); constrain(c) { start.linkTo(z.end, 1.dp); start.linkTo(parent.start, 1.dp); Unit }; Unit }
    run { val z = createHorizontalChain(c); createVerticalChain(c, createHorizontalChain(c)); createVerticalChain(z, c); constrain(c) { top.linkTo(z.bottom, 1.dp); top.linkTo(parent.top, 1.dp); bottom.linkTo(parent.bottom, 1.dp); Unit }; Unit }
    run { val z: LayoutReference = createHorizontalChain(c); createVerticalChain(z, c); constrain(c) { top.linkTo(z.bottom, 1.dp); top.linkTo(parent.top, 1.dp); Unit }; Unit }
    run { val z: LayoutReference; z = createHorizontalChain(c); createVerticalChain(z, c); constrain(c) { top.linkTo(parent.top, 1.dp); Unit }; Unit }
    run { val z = c.withChainParams(1.dp); createVerticalChain(z, c); constrain(c) { top.linkTo(parent.top, 1.dp); top.linkTo(z.bottom, 1.dp); Unit }; Unit }
    run { val z = listOf(c, lr); createVerticalChain(z[0], z.first(), c); constrain(c) { top.linkTo(parent.top, 1.dp); Unit }; Unit }
    run { val z = listOf(c, createVerticalChain(c)).first(); createVerticalChain(z, c); constrain(c) { top.linkTo(parent.top, 1.dp); Unit }; Unit }
}
