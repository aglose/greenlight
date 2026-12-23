package test.pkg.inf

import androidx.annotation.GuardedBy

class Item { @GuardedBy("this") fun use() {}; @GuardedBy("this") val size = 1; val more = Item(); fun self() = this }
class Other { fun use() {}; val size = 1 }
fun make() = Item()
fun make2(): Item = Item()
fun <T> same(t: T): T = t
fun over(a: Int) = Item()
fun over(a: String) = Other()
fun Thing() = Item()
class Thing2; fun Thing2(a: Int) = Item()
fun mk() = Item()
open class Sup { protected fun make() = Other(); open val d = make(); companion object { fun mk() = Other() } }
class A1 { val a = make(); val b = make2(); val c = same(Item()); val d = over(1); val e = over("a"); val f = Thing(); val g = Thing2(1); private fun make2() = Other() }
class A2 : Sup() { val a = make(); val b = mk(); val c = make2(); override val d = super.d }
class A3 { val a = make(); companion object { fun make() = Other(); val b = make() }; class N { val a = make() } }
class A4 { val a = Item(); val b = Other(); class Item { fun use() {}; val size = 0 }; val c get() = Item(); fun d() = Item(); fun e() = Other() }
class A5(make: () -> Other, val item: Item) { val a = make(); val b = item; val c = item.more; val d = if (a == null) Item() else Item(); val e = item.self() }
class A6 { val a by lazy { Item() }; val b = lazy { Item() }; val c = listOf(Item()); val d = run { Item() }; val e = Item().apply { use() }; val f = object { val z = Item() }; var g = null ?: Item() }
val make: () -> Other = { Other() }
class A7 { private val make = { Other() }; val a = make(); operator fun Int.invoke() = 1 }
