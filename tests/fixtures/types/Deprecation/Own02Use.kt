package u2

import d2.*

fun use(b: Base, d: Derived, s: SelfRef) {
    val a1: d2.OldOuter? = null
    val a2: Outer.OldNested? = null
    val a3: Outer.Fine? = null
    val a4: OldOuter.FineNested? = null
    OldOuter.Obj.x()
    OldOuter.c
    OldOuter.Companion.c
    b.f()
    b.g()
    b.p
    d.f()
    d.g()
    d.p
    FineSub().f()
    FineSub().p
    Ctor(1)
    Ctor(a = 1)
    Ctor(1).a
    Ctor(1, 2).b
    val acc = Acc()
    acc.x
    acc.y
    acc.y = 3
    acc.z
    acc.z = 4
    acc.w
    constMsg()
    concatMsg()
    rawMsg()
    escMsg()
    warnExplicit()
    posArgs()
    any(1)
    any("s")
    any(1L)
    ovl(1)
    1 oldInfix 2
    "s".extProp
    genFn(1)
    genFn<Int>(1)
    vfn(1, 2)
    lfn { }
    lfn() { }
    WithCtors()
    WithCtors(1)
    FineCtors("x")
    FineCtors()
    try { } catch (e: OldEx) { }
    val k = ClsLit::class
    val k2 = ClsLit::class.java
    val k3 = OldOuter::class
    AliasToOld()
    OldOuter()
    val objx = object : OldI { override fun m() {} }
    val lam = { x: OldOuter -> x }
    val listy: List<OldOuter> = emptyList()
    val mapy = mutableMapOf<String, OldOuter>()
    val safe: Base? = b
    safe?.f()
    safe!!.f()
    val str = "${b.f()} and ${OldOuter()}"
    val ep = d2.annFun()
    d2.OldOuter()
    d2.Outer.OldNested()
    val pf: (Base) -> Unit = Base::f
    val pf2 = b::f
    with(b) { f() }
    b.apply { f() }
}

fun ret(): OldOuter? = null
fun par(x: OldOuter, y: List<OldOuter>?) {}
val topProp: OldOuter? = null
class Holder2(val h: OldOuter?)
class Gen<T : OldOuter>
interface I2 : OldI
class Sub2 : OldI by object : OldI { override fun m() {} }
typealias MyAlias = List<OldOuter>

