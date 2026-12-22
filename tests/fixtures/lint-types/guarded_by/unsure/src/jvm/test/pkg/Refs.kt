package test.pkg.refs

import androidx.annotation.GuardedBy
import missing.lib.A1
import missing.lib.A2

class Pool {
    @GuardedBy("this") fun one(a: A1) {}
    @GuardedBy("this") fun two(a: A1) {}
    @GuardedBy("this") fun two(a: A2) {}
    @GuardedBy("this") fun three(a: Int) {}
    @GuardedBy("this") fun three(a: A2) {}
    @GuardedBy("this") fun four(a: Int) {}
    @GuardedBy("this") fun four(a: String) {}
    @GuardedBy("this") fun five(a: List<A1>) {}
    @GuardedBy("this") fun five(a: A1) {}
    @GuardedBy("this") fun six(a: A1): A2 = TODO()
    @GuardedBy("this") private var x = 1
    fun a(c: Collection<A1>) { c.forEach(::one); c.forEach(this::one); c.map(::one); c.onEach(::one); c.forEach { one(it) }; synchronized(this) { c.forEach { one(it); x } } }
    fun b(c: List<A1>, d: List<A2>) { c.forEach(::two); d.forEach(::two); c.map(::two); d.map(this::two) }
    fun c(c: List<Int>, d: List<A2>) { c.forEach(::three); d.forEach(::three); c.map(::three); d.map(this::three) }
    fun d(c: List<Int>, d: Set<String>) { c.forEach(::four); d.forEach(::four); c.map(::four); d.map(this::four) }
    fun e(c: List<List<A1>>, d: Array<A1>, m: Map<A1, Int>) { c.forEach(::five); d.forEach(::five); d.forEach(::one); d.map(::one); m.forEach { x }; m.keys.forEach(::one); m.keys.forEach { x } }
    fun f(c: MutableList<A1>, m: MutableMap<A1, A2>, s: Sequence<A1>) { c.forEach { x }; c.replaceAll { x; it }; c.replaceAll(::seven); m.forEach { x }; m.forEach { (k, v) -> x }; m.forEach { k, v -> x }; s.forEach { x }; s.forEach(::one); s.map(::six); c.map(::six).forEach { x } }
    fun g(c: List<A1>?) { c?.forEach(::one); c?.forEach { x }; c?.map(::one); listOf<A1>().forEach(::one); c.orEmpty().forEach(::one); c?.let { it.forEach(::one) } }
    fun h(c: A1) { c.items.forEach(::one); c.items.forEach { x }; c.let(::one); c.apply(::one); c.forEach(::one); c.forEach { x }; run { x } }
    @GuardedBy("this") fun seven(a: A1): A1 = a
}
