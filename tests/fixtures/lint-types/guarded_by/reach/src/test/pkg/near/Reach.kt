package test.pkg.near

import android.view.View
import androidx.annotation.GuardedBy

interface Item { @get:GuardedBy("this") val url: String }
class Real(override val url: String) : Item
class Tagged { @GuardedBy("this") var n = 0; @GuardedBy("this") fun hit() {} }
fun print(t: Tagged) {}
@GuardedBy("Reach.LOCK") fun send(text: String) {}
val Item?.url: String get() = this?.url ?: ""
fun Tagged?.hit() {}

open class Base {
    protected val tag: Tagged = Tagged()
    private val secret = Tagged()
    @GuardedBy("this") private var hidden = 0
    @GuardedBy("this") protected var kept = 0
    @GuardedBy("this") fun show(n: Int) {}
    @GuardedBy("this") fun print(t: Tagged) {}
    @GuardedBy("this") fun log(vararg n: Int) {}
}
val hidden = 1
val secret = "s"
fun show(s: String) {}
fun log(s: String) {}

class Reach(val view: View) : Base() {
    fun a() { hidden; kept; secret.length; tag.n; show(1); show("x"); print("x"); print(Tagged()); log(1, 2); log("x"); log() }
    fun b() = view.apply { tag; tag.toString(); context; hidden; kept; show(2) }
    fun c() { val t = tag; t.n; view.run { val u = tag; u.hashCode() } }
    fun d(item: Item?, tagged: Tagged?) { item.url; item?.url; tagged.hit(); tagged?.hit(); if (item != null) item.url; if (tagged != null) { tagged.hit(); tagged.n } }
    fun e() { fun rec(n: Int) { if (n > 0) rec(n - 1) }; rec(1); listOf(tag).forEach { it.n; it.hit() }; for (t in listOf(tag)) t.n }
    fun f() { with(tag) { n; hit() }; tag.let { it.n }; tag.let { t -> t.hit() } }
    fun g() { listOf(1).forEach { show(it) }; val k: Any = 1; if (k is Int) show(k); val l = 3; show(l); show(l + 1); show(n = 4) }
    class Nested(val base: Base) {
        fun a() { hidden; base.show(1) }
    }
    inner class Inner { fun a() { kept; show(1); hidden } }
    companion object {
        val LOCK = Any()
        @GuardedBy("LOCK") var state = 0
        @GuardedBy("LOCK") private var inside = 0
        fun a() { state; inside; hidden; send("x") }
    }
    fun h() { state; inside; send("x"); synchronized(LOCK) { state; inside; send("x") } }
    fun rec2() { fun show(n: Int) { if (n > 0) show(n - 1) }; show(3) }
}
class Outer {
    @GuardedBy("this") private var v = 0
    @GuardedBy("this") fun rec() {}
    fun a() { ArrayList<String>().apply { fun rec() { if (isEmpty()) rec() } ; rec() } }
    fun b() = object : Runnable { override fun run() { v; rec(); v = 1 } }
    fun c() { class L { fun q() { v; rec() } }; L().q() }
    class Sub { fun q(o: Outer) { o.v; o.rec() } }
    private val o = object : Base() { fun q() { kept; show(1); hidden; v } }
}
