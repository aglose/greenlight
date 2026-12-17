package use

import decls.OldClass
import decls.OldObject
import decls.OldAlias
import decls.NewAlias
import decls.oldFun
import decls.overloaded
import decls.oldVal
import decls.Holder
import decls.E
import decls.errFun
import decls.withReplace
import decls.emptyMsg
import decls.multiMsg
import decls.OldAnn
import decls.getValue
import decls.oldExt
import decls.OldGeneric
import decls.OldIface
import decls.OldClass as AliasedOld

class Sub : OldClass()
class Impl : OldIface

fun calls(h: Holder) {
    oldFun()
    decls.oldFun()
    OldClass()
    OldClass().member()
    OldClass().oldMember()
    OldClass.create()
    OldClass.Companion.create()
    val o = OldObject
    val x: OldAlias = ""
    val y: NewAlias? = null
    val z: OldClass? = null
    overloaded(1)
    overloaded("s")
    val v = oldVal
    h.oldProp = 3
    val p = h.oldProp
    val g = h.halfOld
    h.halfOld = 2
    h.halfOldSet = 3
    val q = h.halfOldSet
    Holder("x")
    h + h
    h()
    h[0]
    for (i in h) {}
    val d by h
    E.B
    E.A
    errFun()
    withReplace()
    emptyMsg()
    multiMsg()
    "a".oldExt()
    val gg: OldGeneric<Int>? = null
    val ref = ::oldFun
    val ref2 = OldClass::oldMember
    val t = "$oldVal"
    val ac: AliasedOld? = null
    val isIt = z is OldClass
    val cast = z as? OldClass
}

@OldAnn
fun annotated() {}

@Deprecated("self")
fun usesInsideDeprecated() { oldFun() }

@Suppress("DEPRECATION")
fun suppressed() { oldFun() }

@Suppress("deprecation")
fun suppressedLower() { oldFun() }

class OverridesOld : OldClass() {
}
