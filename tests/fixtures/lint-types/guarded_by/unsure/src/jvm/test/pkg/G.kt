package test.pkg.get

import androidx.annotation.GuardedBy

@JvmInline value class W(val i: Int) { @GuardedBy("getX()") fun q() {}; val x get() = 1 }
var top: W = W(1)
val W.ext: W get() = this
val W.ext2: Int get() = 1
val Int.ext3: W get() = W(1)
val inf = W(1)
var nul: W? = null
internal val int: W = W(1)
private val pri: W = W(1)
val body: W get() = W(1)
fun ret(): W = W(1)
fun arg(a: W) = 1
fun W.rec() = 1
fun inf2() = W(1)
suspend fun sus(): W = W(1)
fun list(): List<W> = listOf()
@GuardedBy("getTop()") fun a1() {}
@GuardedBy("setTop()") fun a2() {}
@GuardedBy("getExt()") fun a3() {}
@GuardedBy("getExt2()") fun a4() {}
@GuardedBy("getExt3()") fun a5() {}
@GuardedBy("getInf()") fun a6() {}
@GuardedBy("getNul()") fun a7() {}
@GuardedBy("setNul()") fun a8() {}
@GuardedBy("getInt()") fun a9() {}
@GuardedBy("getPri()") fun b1() {}
@GuardedBy("getBody()") fun b2() {}
@GuardedBy("ret()") fun b3() {}
@GuardedBy("arg()") fun b4() {}
@GuardedBy("rec()") fun b5() {}
@GuardedBy("inf2()") fun b6() {}
@GuardedBy("sus()") fun b7() {}
@GuardedBy("list()") fun b8() {}
@GuardedBy("GKt.getTop()") fun b9() {}
@GuardedBy("GKt.ret()") fun c1() {}
fun use() { a1(); a2(); a3(); a4(); a5(); a6(); a7(); a8(); a9(); b1(); b2(); b3(); b4(); b5(); b6(); b7(); b8(); b9(); c1(); synchronized(top) { a1(); b9() }; synchronized(ret()) { b3(); c1() }; synchronized(body) { b2() }; synchronized(inf) { a6() } }
class Me {
    var top: W = W(1); val body: W get() = W(1); fun ret(): W = W(1); fun arg(a: W) = 1; fun inf2() = W(1); val inf = W(1)
    @GuardedBy("getTop()") fun a1() {}
    @GuardedBy("getBody()") fun b2() {}
    @GuardedBy("ret()") fun b3() {}
    @GuardedBy("arg()") fun b4() {}
    @GuardedBy("inf2()") fun b6() {}
    @GuardedBy("getInf()") fun b7() {}
    fun use() { a1(); b2(); b3(); b4(); b6(); b7() }
}
object Ob { fun ret(): W = W(1); val p: W = W(1); @GuardedBy("ret()") fun a() {}; @GuardedBy("getP()") fun b() {}; @JvmStatic fun rs(): W = W(1); @GuardedBy("rs()") fun c() {}; fun use() { a(); b(); c() } }
