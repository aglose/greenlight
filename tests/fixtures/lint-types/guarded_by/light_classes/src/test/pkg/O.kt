package test.pkg

import androidx.annotation.GuardedBy

@JvmInline value class Own(val v: String) {
    val lock: Any get() = this
    fun m() = this
    @GuardedBy("getLock()") fun a() {}
    @GuardedBy("m()") fun b() {}
    @GuardedBy("v") fun c() {}
    @GuardedBy("getV()") fun d() {}
    @GuardedBy("this") fun e() {}
    @GuardedBy("Own.class") fun f() {}
    @get:GuardedBy("this") val g get() = 1
    @get:GuardedBy("missing") val h get() = 1
    val i @GuardedBy("missing") get() = e()
    fun use() { a(); b(); c(); d(); e(); f(); g; h; synchronized(this) { e() } }
    fun ref() = listOf(::e, ::g)
}
fun useOwn(o: Own) { o.a(); o.b(); o.c(); o.d(); o.e(); o.f(); o.g; o.h; println(o::g) }
