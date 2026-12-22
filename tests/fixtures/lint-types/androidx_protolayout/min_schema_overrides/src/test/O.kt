package test

import androidx.wear.protolayout.expression.RequiresSchemaVersion

interface T1<T> { @RequiresSchemaVersion(major = 1, minor = 200) fun m(t: T): Any }
interface R1<T> { @RequiresSchemaVersion(major = 1, minor = 200) fun m(): T }
interface P1 { @RequiresSchemaVersion(major = 1, minor = 200) fun m(t: List<Int>): Any }
interface P2 { @RequiresSchemaVersion(major = 1, minor = 200) fun m(t: List<CharSequence>): Any }
interface P3 { @RequiresSchemaVersion(major = 1, minor = 200) fun m(f: (CharSequence) -> CharSequence): Any }
interface P4<T> { @RequiresSchemaVersion(major = 1, minor = 200) fun m(t: List<T>): Any }
interface P5<T> { @RequiresSchemaVersion(major = 1, minor = 200) fun m(t: (T) -> Unit): Any }
interface P6<T> { @RequiresSchemaVersion(major = 1, minor = 200) suspend fun m(t: T): T }
interface P7<T> { @RequiresSchemaVersion(major = 1, minor = 200) fun m(vararg t: T): Any }
interface P8 { @RequiresSchemaVersion(major = 1, minor = 200) fun <X> m(t: X): Any }
interface P9<T> { @RequiresSchemaVersion(major = 1, minor = 200) fun T.x9(): Any }
interface P10<T : Any> { @RequiresSchemaVersion(major = 1, minor = 200) fun m(t: Array<T>): Any }
abstract class Q1<A, B> { @RequiresSchemaVersion(major = 1, minor = 200) abstract fun m(a: A, b: B): Any }
typealias LI = List<Int>

class A1 : T1<Int> { override fun m(t: Int) = 1; fun g() = m(1) }
class A2 : T1<String> { override fun m(t: String) = 1; fun g() = m("") }
class A3 : T1<List<Int>> { override fun m(t: List<Int>) = 1; fun g() = m(listOf()) }
class A4 : T1<List<String>> { override fun m(t: List<String>) = 1; fun g() = m(listOf()) }
class A5 : T1<List<CharSequence>> { override fun m(t: List<CharSequence>) = 1; fun g() = m(listOf()) }
class A6 : T1<MutableList<CharSequence>> { override fun m(t: MutableList<CharSequence>) = 1; fun g() = m(mutableListOf()) }
class A7 : T1<Array<String>> { override fun m(t: Array<String>) = 1; fun g() = m(arrayOf()) }
class A8 : T1<IntArray> { override fun m(t: IntArray) = 1; fun g() = m(intArrayOf()) }
class A9 : T1<Int?> { override fun m(t: Int?) = 1; fun g() = m(1) }
class A10 : T1<Unit> { override fun m(t: Unit) = 1; fun g() = m(Unit) }
class A11 : T1<(Int) -> Unit> { override fun m(t: (Int) -> Unit) = 1; fun g() = m {} }
class A12 : T1<() -> Unit> { override fun m(t: () -> Unit) = 1; fun g() = m {} }
class A13 : T1<Map<String, Int>> { override fun m(t: Map<String, Int>) = 1; fun g() = m(mapOf()) }
class A14 : T1<Pair<String, Int>> { override fun m(t: Pair<String, Int>) = 1; fun g() = m("" to 1) }
class A15 : T1<LI> { override fun m(t: LI) = 1; fun g() = m(listOf()) }
class A16 : T1<Class<*>> { override fun m(t: Class<*>) = 1; fun g() = m(Int::class.java) }
class A17 : T1<List<*>> { override fun m(t: List<*>) = 1; fun g() = m(listOf(1)) }
class A18<T> : T1<T> { override fun m(t: T) = 1; fun g(t: T) = m(t) }
class A19<T> : T1<List<T>> { override fun m(t: List<T>) = 1; fun g() = m(listOf()) }
class A20 : T1<Comparable<String>> { override fun m(t: Comparable<String>) = 1; fun g() = m("") }
class A21 : T1<Any> { override fun m(t: Any) = 1; fun g() = m("") }
class A22 : T1<Runnable> { override fun m(t: Runnable) = 1; fun g() = m(Runnable {}) }
class A23 : T1<UInt> { override fun m(t: UInt) = 1; fun g() = m(1u) }
class A24 : T1<Nothing?> { override fun m(t: Nothing?) = 1; fun g() = m(null) }
class A25 : T1<List<List<Int>>> { override fun m(t: List<List<Int>>) = 1; fun g() = m(listOf()) }
class A26 : T1<kotlin.reflect.KClass<*>> { override fun m(t: kotlin.reflect.KClass<*>) = 1; fun g() = m(Int::class) }
object A27 : T1<String> { override fun m(t: String) = 1; fun g() = m("") }
class A28 : T1<java.util.ArrayList<Int>> { override fun m(t: java.util.ArrayList<Int>) = 1; fun g() = m(arrayListOf()) }

class B1 : R1<Int> { override fun m() = 1; fun g() = m() }
class B2 : R1<List<Int>> { override fun m() = listOf<Int>(); fun g() = m() }
class B3 : R1<Unit> { override fun m() {}; fun g() = m() }
class B4 : R1<UInt> { override fun m() = 1u; fun g() = m() }

class C1 : P1 { override fun m(t: List<Int>) = 1; fun g() = m(listOf()) }
class C2 : P2 { override fun m(t: List<CharSequence>) = 1; fun g() = m(listOf()) }
class C3 : P3 { override fun m(f: (CharSequence) -> CharSequence) = 1; fun g() = m { it } }
class C4 : P4<Int> { override fun m(t: List<Int>) = 1; fun g() = m(listOf()) }
class C5 : P4<CharSequence> { override fun m(t: List<CharSequence>) = 1; fun g() = m(listOf()) }
class C6 : P4<List<Int>> { override fun m(t: List<List<Int>>) = 1; fun g() = m(listOf()) }
class C7 : P5<Int> { override fun m(t: (Int) -> Unit) = 1; fun g() = m {} }
class C8 : P6<String> { override suspend fun m(t: String) = ""; suspend fun g() = m("") }
class C9 : P6<List<Int>> { override suspend fun m(t: List<Int>) = t; suspend fun g() = m(listOf()) }
class C10 : P6<Unit> { override suspend fun m(t: Unit) {}; suspend fun g() = m(Unit) }
class C11 : P7<String> { override fun m(vararg t: String) = 1; fun g() = m("") }
class C12 : P8 { override fun <Y> m(t: Y) = 1; fun g() = m("") }
class C13 : P9<String> { override fun String.x9() = 1; fun g() = "".x9() }
class C14 : P9<List<Int>> { override fun List<Int>.x9() = 1; fun g() = listOf(1).x9() }
class C15 : P10<String> { override fun m(t: Array<String>) = 1; fun g() = m(arrayOf("")) }
class C16 : Q1<String, List<Int>>() { override fun m(a: String, b: List<Int>) = 1; fun g() = m("", listOf()) }
class C17 : Q1<String, Int>() { override fun m(a: String, b: Int) = 1; fun g() = m("", 1) }
abstract class D0<T> : T1<T>
class D1 : D0<List<Int>>() { override fun m(t: List<Int>) = 1; fun g() = m(listOf()) }
class D2 : D0<String>() { override fun m(t: String) = 1; fun g() = m("") }
fun u(a: A3, b: A2, c: T1<List<Int>>) { a.m(listOf()); b.m(""); c.m(listOf()); object : T1<List<Int>> { override fun m(t: List<Int>) = 1 }.m(listOf()) }
