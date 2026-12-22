package test.pkg.nul

import androidx.annotation.GuardedBy

class Q
fun <T> laterOn(t: T, b: T.() -> Unit) {}
val Any.one: Int get() = 1
@GuardedBy("this") var one: Int = 0
@get:GuardedBy("this") val Any.two: Int get() = 1
@GuardedBy("this") var two: Int = 0
fun Any.three() {}
@GuardedBy("this") fun three() {}
val Q.four: Int get() = 1
@GuardedBy("this") var four: Int = 0
var name: Q? = null
fun a(q: Q?) { laterOn(q) { one; two; three(); four }; with(q) { one; two; three(); four } }
fun b(q: Q) { laterOn(q) { one; two; three(); four }; with(q) { one; two; three(); four } }
fun c() { laterOn(name) { one; two; three(); four; synchronized(this) { one; two; three(); four } } }
fun Q?.d() { one; two; three(); four }
fun Q.e() { one; two; three(); four }
fun <T> f(t: T) { with(t) { one; two; three() } }
fun g() { one; two; three(); four }
fun h(s: String) { with(s) { one; two; three(); four } }
@GuardedBy("this") fun Any.five() {}
@GuardedBy("this") fun Any?.six() {}
@get:GuardedBy("this") val Any?.seven: Int get() = 1
@get:GuardedBy("this") val Q.eight: Int get() = 1
@GuardedBy("this") fun Q.nine() {}
fun i(q: Q?) { with(q) { five(); six(); seven; eight; nine(); this?.five(); this?.eight }; q?.run { five(); two; seven; eight; nine() }; q?.apply { two; with(this) { two } } }
fun Q?.j() { five(); six(); seven; eight; nine(); if (this != null) { five(); two; eight; nine() }; this ?: return; two; eight; five() }
fun Q.k(q: Q?) { with(q) { five(); two; eight; nine(); seven } }
fun l(q: Q?) { if (q != null) with(q) { two; eight; five() }; q!!.run { two; eight }; with(q!!) { two }; q.let { it.two } }
class Mem { fun m(q: Q?) { with(q) { two; five(); eight; ext; fu() } }; @get:GuardedBy("this") val Any.ext: Int get() = 1; @GuardedBy("this") fun Any.fu() {} }
@GuardedBy("this") fun Any.ten() {}
fun ten() {}
fun m(q: Q?) { with(q) { ten() }; with(q!!) { ten() }; q?.run { ten() } }
