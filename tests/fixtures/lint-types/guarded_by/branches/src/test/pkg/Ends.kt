package test.pkg.ends

import androidx.annotation.GuardedBy

// What a branch, a lambda and a block end with.
fun later(b: () -> Unit) {}
fun <T> later2(b: () -> T) {}
class C {
    val own = Any()
    @GuardedBy("own") fun h() = 1
    fun t1(a: Int) { when (a) { 1 -> { class L { val a = h() } } } }
    fun t2(a: Int) { when (a) { 1 -> { fun l() = h() } } }
    fun t3(a: Int) { when (a) { 1 -> { fun l() { h() } } } }
    fun t4(a: Int) { when (a) { 1 -> { val l = h() } } }
    fun t5(a: Int) { when (a) { 1 -> { val (l, m) = listOf(h(), 1) } } }
    fun t6(a: Int) { when (a) { 1 -> { class L { fun a() = h() } } } }
    fun t7(a: Int) { when (a) { 1 -> { class L { init { h() } } } } }
    fun t8(a: Int) { when (a) { 1 -> { var z = 1; z = h() } } }
    fun t9(a: Int) { when (a) { 1 -> { while (h() == 1) h() } } }
    fun t10(a: Int) { when (a) { 1 -> { for (i in 0..h()) h() } } }
    fun t11(a: Int) { when (a) { 1 -> { object { val a = h() } } } }
    fun t12(a: Int) { when (a) { 1 -> { do { h() } while (h() == 1) } } }
    fun t13(a: Int) { when (a) { 1 -> { class L { val a = h() }; 1 } } }
    fun t14(a: Int) { when (a) { 1 -> { @Suppress("X") h() } } }
    fun t15(a: Int) { when (a) { 1 -> { l@ h() } } }
    fun l1() { later { class L { val a = h() } } }
    fun l2() { later { fun l() = h() } }
    fun l3() { later { val l = h() } }
    fun l4() { run { class L { val a = h() } } }
    fun l5() { run { val l = h() } }
    fun l6() { run { fun l() = h() } }
    fun l7() { later2 { class L { fun a() = h() } } }
    fun l8() { later { while (h() == 1) h() } }
    fun l9() { run { var z = 1; z = h() } }
    fun l10() { run { val (l, m) = listOf(h(), 1) } }
    fun l11() { run { object { val a = h() } } }
    fun i1(a: Int) { if (a == 1) { class L { val a = h() } } }
    fun i2(a: Int) { if (a == 1) { class L { val a = h() } } else { fun l() = h() } }
    fun i3(a: Int) { val z = if (a == 1) { val l = h() } else { h() } }
    fun y1() { try { class L { val a = h() } } finally { class L { val a = h() } } }
    fun y2() { try { val l = h() } catch (e: Exception) { val l = h() } }
    fun f1() { class L { val a = h() } }
    fun f2() { fun l() = h() }
    fun e1(a: Int?) { a ?: run { class L { val a = h() } } }
    fun e2(a: Int?) { val z = a ?: when (a) { 1 -> { fun l() = h() } else -> { val m = h() } } }
    fun n1(a: Int) { when (a) { 1 -> { when (a) { 1 -> { class L { val a = h() } } } } } }
    fun n2(a: Int) = when (a) { 1 -> { fun l() = h() } else -> { val l = h() } }
    fun n3(a: Int) { when { h() == 1 -> { interface L { fun a() = h() } } } }
    fun n4(a: Int) { when { h() == 1 -> { typealias L = Int } } }
    fun w1() { while (true) { class L { val a = h() } } }
    fun an() { val z = fun() { class L { val a = h() } } }
    val p get() = run { class L { val a = h() } }
}
