package test.pkg.order

import androidx.annotation.GuardedBy

open class S(a: Int)
interface I
class C {
    private val l = java.util.concurrent.locks.ReentrantLock()
    val any: Any = 1
    @GuardedBy("l") fun h() = 1
    @GuardedBy("l") fun mk() = object : I {}
    @GuardedBy("l") private var x = 0
    fun a1() { l.lock(); class L(p: Int = h()) { val a = h() } }
    fun a2() { l.lock(); class L(val p: Int = h()) { val a = h() } }
    fun a3() { l.lock(); class L(p: Int = h()) : S(h()) }
    fun a4() { l.lock(); class L(p: Int = h()) : S(h()) { init { h() } } }
    fun a5() { l.lock(); class L : S(h()) { init { h() } } }
    fun a6() { l.lock(); class L : S(h()) { val a = h() } }
    fun a7() { l.lock(); class L(p: Int = h(), val q: Int = h(), var r: Int = h()) : S(h()) { val a = h(); init { h() }; fun f() = h(); val g get() = h() } }
    fun a8() { l.lock(); object : S(h()) { val a = h() } }
    fun a9() { l.lock(); object : S(1) { init { h() }; val a = h() } }
    fun b1() { l.lock(); class L { class M { val a = h() }; val b = h() } }
    fun b2() { l.lock(); class L { fun f() = h(); val b = h() } }
    fun b3() { l.lock(); class L { val g get() = h(); fun f() = h() } }
    fun b4() { l.lock(); class L { fun f() = h(); val g get() = h() } }
    fun b5() { l.lock(); class L { fun f() = h(); init { h() } } }
    fun b6() { l.lock(); class L { fun f() = h(); constructor(a: Int = h()) { h() } } }
    fun b7() { l.lock(); class L(val p: Int = h()) { fun f() = h(); constructor() : this(h()) { h() } } }
    fun b8() { l.lock(); class L { val a by lazy { h() }; val b = h() } }
    fun b9() { l.lock(); class L { init { h() }; val b = h() } }
    fun c1() { l.lock(); class L { init { h() }; init { h() } } }
    fun c2() { l.lock(); class L { var b: Int = 0; set(v) { h() }; get() = h() } }
    fun c3() { l.lock(); object : S(h()), I by mk() { val a = h() } }
    fun c4() { l.lock(); class L { companion object { val z = c.h() }; val b = h() } }
    fun d1(a: Int) { if (a == 1) h() else if (a == 2) h() }
    fun d2(a: Any) = when { a is Int -> 1; a == 1 -> 2; else -> 3 }
    fun d3(a: Any) = when (a) { is Int if h() == 1 -> h(); else if h() == 2 -> h(); else -> h() }
    fun d4(a: Any) = when (a) { is Int if any == h() && x == 1 -> 1; is String if (l.withLock2 { h() } == 1) -> 2; else -> 3 }
    fun d5(a: Any) { l.lock(); when (a) { is Int if h() == 1 -> 1; else -> h() } }
    fun d6(a: Any) { when (a) { is Int if later { h() } -> 1; else -> 1 } }
    fun d7(a: Any) { when (a) { is Int if listOf(1).any { it == h() } -> 1; else -> 1 } }
    fun later(b: () -> Unit) = true
    inline fun <T> Any.withLock2(b: () -> T) = b()
}
val c = C()
