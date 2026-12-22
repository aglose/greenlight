package test.pkg.props

import androidx.annotation.GuardedBy
import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

open class Animal {
    @GuardedBy("this") open fun f() = 1
    @get:GuardedBy("this") open val p = 1
}
class Dog : Animal() {
    override fun f() = 2
    override val p = 2
}

@OptIn(ExperimentalContracts::class)
fun Animal.isDog(): Boolean {
    contract { returns(true) implies (this@isDog is Dog) }
    return this is Dog
}
@OptIn(ExperimentalContracts::class)
fun needDog(a: Any?) {
    contract { returns() implies (a is Dog) }
}

fun c1(a: Animal) { if (a.isDog()) { a.f(); a.p } else a.f() }
fun c2(a: Animal) { needDog(a); a.f(); a.p }
fun c3(a: Animal) { if (!a.isDog()) return; a.f() }
fun c4(a: Animal) { a.f(); needDog(a); a.f(); a.apply { f(); p } }
fun Animal.c5() { if (isDog()) { f(); p; this.f() } }
fun Animal.c6() { needDog(this); f(); p; this.p }
fun c7(a: Animal) { if (a is Dog) { a.apply { f(); p }; a.run { this.f() }; with(a) { p } } }
fun c8(a: Animal) { (a as Dog).apply { f(); p }; a.f() }
fun c9(a: Animal) { a.takeIf { it is Dog }?.apply { f() } }
fun c10(a: Animal?) { if (a == null) return; a.f(); a?.p }
fun c11(a: Animal, d: Dog) { if (a == d) a.f(); if (a === d) a.f() }
fun c12(vararg a: Animal) { a.forEach { it.f() }; a.filterIsInstance<Dog>().forEach { it.f(); it.p } }
fun c13(p: Pair<Animal, Dog>) { p.first.f(); p.second.f(); val (x, y) = p; x.f(); y.f() }
fun c14(m: Map<String, Animal>, n: Map<Dog, Animal>) { m["x"]?.f(); m.getValue("").p; for ((k, v) in n) { k.f(); v.f() }; n.forEach { (k, v) -> k.p; v.p } }
fun c15() { listOf(Dog()).first().f(); listOf(Dog(), Animal()).first().f(); sequenceOf(Dog()).map { it }.first().p }
fun <T : Animal> c16(t: T) = t.f()
fun c17(b: Boolean, a: Animal, d: Dog) { (if (b) a else d).f(); (if (b) d else d).f(); (a ?: d).p; val z = when { b -> d; else -> a }; z.f() }
fun c18(a: Any) { when (a) { is Dog -> a.f(); is Animal -> a.f() }; if (a is Animal && a !is Dog) a.f() }
fun c19(f: () -> Dog, g: (Animal) -> Unit, h: Animal.() -> Unit) { f().f(); f().p; g(Dog().apply { f() }) }
fun c20(a: Animal) { val s = object : Any() { val an = Dog(); fun q() = an.f() }; s.an.f(); s.q() }
suspend fun c21(a: Lazy<Dog>, b: Lazy<Animal>) { a.value.f(); b.value.f(); val c by a; c.f(); val e by lazy { Animal() }; e.f() }
fun Dog.d1() { f(); p; this.f(); super.toString() }
fun Animal.d1() { f(); p; this.f() }
