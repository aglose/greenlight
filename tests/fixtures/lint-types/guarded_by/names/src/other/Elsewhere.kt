package other

import androidx.annotation.GuardedBy
import test.pkg.NamedCompanion
import test.pkg.NamedCompanion.Factory.g
import test.pkg.NamedCompanion.Factory.g as gg
import test.pkg.Operators.guardedValue as gv
import test.pkg.Single
import test.pkg.c
import test.pkg.d as dd
import test.pkg.d
import test.pkg.WithCompanion

fun elsewhere(w: WithCompanion) {
    NamedCompanion.g()
    NamedCompanion.h()
    NamedCompanion.Factory.i()
    g()
    gg()
    synchronized(NamedCompanion) { gg() }
    c++
    gv
    gv = 1
    test.pkg.Operators(1)
    test.pkg.Operators.invoke(1)
    d()
    dd()
    test.pkg.d()
    w.byDefault()
    w.abstractProperty
    synchronized(w) { w.byDefault(); w.abstractProperty++ }
    synchronized(NamedCompanion) { g(); NamedCompanion.g(); NamedCompanion.w++ }
    println(NamedCompanion.w)
}

class Impl : WithCompanion {
    override var abstractProperty = 1
    fun f() { byDefault(); abstractProperty++; synchronized(this) { byDefault() } }
    override fun byDefault() { super.byDefault() }
}
