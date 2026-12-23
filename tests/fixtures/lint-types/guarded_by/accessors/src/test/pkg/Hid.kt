package hid

import androidx.annotation.GuardedBy

open class Hid {
    @Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("this") private val a0 = 1
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("this") private val a = 1
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("this") val b = 1
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("this") private var c = 1
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("this") var d = 1
    @set:Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("this") var e = 1
    @set:Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("this") private var f = 1
    @get:Deprecated("", level = DeprecationLevel.ERROR) @GuardedBy("this") private val g = 1
    @get:Deprecated("", level = DeprecationLevel.WARNING) @GuardedBy("this") val h = 1
    @Deprecated("") @GuardedBy("this") val i = 1
    @JvmSynthetic @GuardedBy("this") val j = 1
    @JvmSynthetic @GuardedBy("this") private var k = 1
    @JvmSynthetic @GuardedBy("this") var l = 1
        get() = field
        set(v) { field = v }
    @JvmSynthetic @GuardedBy("this") internal val m: Array<Int> = arrayOf(1)
        get() = field
    @GuardedBy("this") internal val n: Array<Int> = arrayOf(1)
        get() = field
    @field:JvmSynthetic @field:GuardedBy("this") var o = 1
        get() = field
        set(v) { field = v }
    @Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("this") var p = 1
        get() = field
        set(v) { field = v }
    @get:JvmSynthetic @GuardedBy("this") private var q = 1
    @get:JvmSynthetic @GuardedBy("this") var r = 1
    @get:JvmSynthetic @set:JvmSynthetic @GuardedBy("this") var s = 1
    @get:JvmSynthetic @field:GuardedBy("this") var t: Any = 1
    @get:JvmSynthetic var u: Any = 1
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) var v: Any = 1
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) private var w: Any = 1
    @Deprecated("", level = DeprecationLevel.HIDDEN) private var x: Any = 1
    @Deprecated("", level = DeprecationLevel.HIDDEN) var y: Any = 1
    fun use() { a0; a; b; c; d; e; f; g; h; i; j; k; l; m; n; o; p; q; r; s; t; c = 1; d = 1; e = 1; f = 1; k = 1; l = 1; o = 1; p = 1; q = 1; r = 1; s = 1; t = 1 }
    fun use(o1: Hid) { o1.a; o1.b; o1.c; o1.d; o1.e; o1.f; o1.g; o1.h; o1.i; o1.j; o1.k; o1.l; o1.m; o1.n; o1.o; o1.p; o1.q; o1.r; o1.s; o1.t }
    fun locks() { synchronized(u) { }; synchronized(v) { }; synchronized(w) { }; synchronized(x) { }; synchronized(y) { }; synchronized(t) { }; synchronized(this.u) { }; synchronized(this.v) { } }
    fun refs() { this::b; this::d; this::j; this::l; this::p; this::r; this::a }
    fun lam() { run { a; b; c; d; j; k }; val z = { a; b; c; d; j } }
}
@get:Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("HidKt.class") private var ta = 1
@get:Deprecated("", level = DeprecationLevel.HIDDEN) @GuardedBy("HidKt.class") var tb = 1
@JvmSynthetic @GuardedBy("HidKt.class") var tc = 1
@JvmSynthetic @GuardedBy("HidKt.class") fun td() = 1
fun tops() { ta; tb; tc; ta = 1; tb = 1; tc = 1; td(); ::td; ::tb; run { ta; tb; td() } }
@JvmInline value class Uv(val i: Int)
class Res { @GuardedBy("this") val a: Result<Int> = Result.success(1); @GuardedBy("this") var b: Result<Int> = Result.success(1); @GuardedBy("this") private var c: UInt = 1u; @GuardedBy("this") var d: Uv = Uv(1); @get:JvmName("e1") @GuardedBy("this") var e: Uv = Uv(1); @get:JvmName("e2") @GuardedBy("this") var f: Result<Int> = Result.success(1); @get:JvmName("e3") @get:GuardedBy("this") var g: Uv = Uv(1); @GuardedBy("this") fun h() = Uv(1); @JvmOverloads @GuardedBy("this") fun i(u: Uv = Uv(1)) = 1; @GuardedBy("this") fun j(u: Uv) = 1; @GuardedBy("this") fun k(r: Result<Int>) = 1
    @JvmName("l1") @GuardedBy("this") fun l(u: Uv) = 1
    fun u() { a; b; c; d; e; f; g; h(); i(); i(Uv(1)); j(Uv(1)); k(a); l(d); b = a; c = 1u; d = d; e = d; f = a; g = d }
    fun u(o: Res) { o.a; o.b; o.d; o.e; o.f; o.g; o.h(); o.i(); o.b = a; o.d = d; o.e = d; o.f = a; o.g = d; run { o.e; o.f }; "${o.e} ${o.f}" }
    fun r() { this::a; this::d; this::e; this::f; this::i; this::j; synchronized(e) { }; synchronized(d) { }; synchronized(f) { }; synchronized(a) { } }
    @GuardedBy("i()") var m1 = 1
    @GuardedBy("Res.i()") var m2 = 1
    @GuardedBy("j()") var m3 = 1
    @GuardedBy("k()") var m4 = 1
    @GuardedBy("getD()") var m5 = 1
    @GuardedBy("l1()") var m6 = 1
    @GuardedBy("getA()") var m7 = 1
    @GuardedBy("setD()") var m8 = 1
    @GuardedBy("h()") var m9 = 1
}
