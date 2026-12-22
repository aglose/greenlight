package test.other

import androidx.annotation.GuardedBy
import test.pkg.Base2
import test.pkg.Shared
import test.pkg.topLevelGuarded
import test.pkg.topLevelGuardedProperty

class Other : Base2() {
    @GuardedBy("Shared.class") private var a = 0
    @GuardedBy("Other.class") private var b = 0

    fun f(s: Shared) {
        s.guarded()
        s.property
        s.property = 1
        s.ctor
        synchronized(s) { s.guarded() }
        synchronized(s.lock) { s.property }
        synchronized(s.lock) { s.ctor }
        inherited++
        inheritedFun()
        byClass()
        synchronized(baseLock) { inherited++; inheritedFun() }
        synchronized(Shared::class.java) { a++ }
        synchronized(Other::class.java) { b++ }
        topLevelGuarded()
        topLevelGuardedProperty
        Shared.companionGuarded()
        Shared.staticGuarded()
    }

    override fun inheritedFun() {
        super.inheritedFun()
    }
}
