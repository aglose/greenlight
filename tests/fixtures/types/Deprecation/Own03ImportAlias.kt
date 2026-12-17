package u3

import d3.*
import d3.DepCls as AliasCls
import d3.depFun as aliasedFun

fun t(w: Wrap, a: Api, impl: ApiImpl, dd: DD, de: DE) {
    val depFun = { }
    depFun()
    val x = DEP_CONST
    depFt()
    depFt.invoke()
    val o = DepObj.x
    DepObj.y()
    val e = En.B
    when (e) { En.A -> {} En.B -> {} }
    val p = Par(1)
    val s = object : Par(1) {}
    val q = AliasCls()
    val q2 = AliasCls("s")
    aliasedFun()
    val c = DepCls()
    val c2 = DepCls(1)
    val c3 = DepCls("x")
    val (m, n) = dd
    val (m2, n2) = de
    dd.copy()
    de.a
    de.copy(a = 1)
    w.m()
    w.p
    w.extDep()
    w.extFine()
    w.ep
    w.ep = 4
    val d by DepDel()
    a.old()
    impl.old()
    "s".dupName()
    dupName("s")
    DepAlias::class
    val v: DepAlias = ""
    listOf(1).forEach { depFun() }
    run { depFun() }
}
class UsesParam(val dc: DepCls) : DepCls(1) { constructor() : this(DepCls()) }
fun defaulted(x: DepCls = DepCls()) {}
fun <T : DepCls> gen(t: T) {}
