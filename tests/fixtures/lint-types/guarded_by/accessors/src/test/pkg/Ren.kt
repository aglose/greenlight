package ren

import androidx.annotation.GuardedBy

open class Ren {
    private val lk = Any()
    @get:JvmName("x1") var a: Any = 1
    @get:JvmName("x2") @set:JvmName("s2") var b: Any = 1
    @set:JvmName("s3") var c: Any = 1
    @get:JvmName("x4") val d: Any = 1
    @get:JvmName("x5") private var e: Any = 1
    @get:JvmName("x6") @GuardedBy("this") var f: Any = 1
    @set:JvmName("s7") @GuardedBy("this") var g: Any = 1
    @get:JvmName("x8") @get:GuardedBy("this") var h: Any = 1
    @set:JvmName("s9") @set:GuardedBy("this") var i: Any = 1
    @set:JvmName("s10") @field:GuardedBy("this") var j: Any = 1
    @get:JvmName("x11") @set:GuardedBy("this") var k: Any = 1
    @set:JvmName("s12") @get:GuardedBy("this") var l: Any = 1
    @get:JvmName("x13") @set:JvmName("s13") @GuardedBy("this") var m: Any = 1
    @get:JvmName("x14") var n: Any get() = 1; set(v) {}
    @get:JvmName("x15") @GuardedBy("this") private var o: Any = 1
    @get:JvmName("getP") @GuardedBy("this") var p: Any = 1
    fun locks() { synchronized(a) { }; synchronized(b) { }; synchronized(c) { }; synchronized(d) { }; synchronized(e) { }; synchronized(f) { }; synchronized(g) { }; synchronized(n) { }; synchronized(p) { } }
    fun uses() { f; g; h; i; j; k; l; m; o; p }
    fun sets() { f = 1; g = 1; h = 1; i = 1; j = 1; k = 1; l = 1; m = 1; o = 1; p = 1 }
    fun q(r: Ren) { r.f; r.g; r.h; r.i; r.j; r.k; r.l; r.m; r.o; r.p; r.f = 1; r.g = 1; r.h = 1; r.i = 1; r.j = 1; r.k = 1; r.l = 1; r.m = 1; r.o = 1; r.p = 1; synchronized(r.a) { }; synchronized(r.b) { }; synchronized(r.c) { }; synchronized(r.d) { }; synchronized(r.n) { } }
    fun str() = "$f $g $h $i $j $k $l $m $o $p"
    @GuardedBy("a") var y1 = 1
    @GuardedBy("x1()") var y2 = 1
    @GuardedBy("b") var y3 = 1
    @GuardedBy("c") var y4 = 1
    @GuardedBy("d") var y5 = 1
    @GuardedBy("getA()") var y6 = 1
    @GuardedBy("x4()") var y7 = 1
    fun ys() { y1; y2; y3; y4; y5; y6; y7; synchronized(a) { y1; y2 }; synchronized(d) { y5; y7 }; synchronized(lk) { y5 } }
}
fun top(r: Ren) { r.f; r.g; r.h; r.i; r.j; r.k; r.l; r.m; r.p; r.f = 1; r.g = 1; synchronized(r.a) { r.y1 }; synchronized(r.b) { r.y3 }; synchronized(r.c) { r.y4 }; synchronized(r.d) { r.y5; r.y7 } }
@get:JvmName("t1") var ta: Any = 1
@get:JvmName("t2") @GuardedBy("RenKt.class") var tb: Any = 1
@set:JvmName("t3") @GuardedBy("RenKt.class") var tc: Any = 1
@JvmName("t4") @GuardedBy("itself") fun td() = Any()
@GuardedBy("RenKt.class") val é: Any = 1
@GuardedBy("RenKt.class") var aÉ: Any = 1
@GuardedBy("RenKt.class") var Éa: Any = 1
@GuardedBy("RenKt.class") var éa: Any = 1
fun tops() { ta; tb; tc; tb = 1; tc = 1; td(); synchronized(ta) { }; synchronized(tb) { }; synchronized(tc) { }; é; aÉ; Éa; éa; aÉ = 1; Éa = 1; éa = 1; synchronized(aÉ) { }; ::aÉ; ::tb; ::td }
object O { @GuardedBy("this") var aÉ: Any = 1; @get:GuardedBy("this") var bÉ: Any = 1; @JvmName("x") @GuardedBy("itself") fun f() = Any(); @JvmName("x9") @GuardedBy("f()") fun g() = Any(); @JvmName("x10") @GuardedBy("g()") fun h() = Any(); @GuardedBy("x()") fun i() = 1
    fun u() { aÉ; bÉ; aÉ = 1; f(); g(); h(); i(); synchronized(aÉ) { } ; synchronized(f()) { f(); g(); i() } } }
