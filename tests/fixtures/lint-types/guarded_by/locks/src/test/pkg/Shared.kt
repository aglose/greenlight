package test.pkg

import androidx.annotation.GuardedBy

class Shared(@GuardedBy("lock") val ctor: Int) {
    val lock = Any()
    @GuardedBy("this") fun guarded() {}
    @get:GuardedBy("lock") @set:GuardedBy("this") var property = 0

    companion object {
        private val monitor = Any()
        @GuardedBy("monitor") fun companionGuarded() {}
        @GuardedBy("monitor") @JvmStatic fun staticGuarded() {}
    }
}

open class Base2 {
    protected val baseLock = Any()
    @GuardedBy("baseLock") @JvmField protected var inherited = 0
    @GuardedBy("baseLock") protected open fun inheritedFun() {}
    @GuardedBy("Base2.class") protected fun byClass() {}
}

private val lockOfFile = Any()

@GuardedBy("lockOfFile")
fun topLevelGuarded() {}

@get:GuardedBy("lockOfFile")
val topLevelGuardedProperty = 0
