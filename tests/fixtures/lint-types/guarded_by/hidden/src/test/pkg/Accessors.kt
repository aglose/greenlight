package test.pkg

import androidx.annotation.GuardedBy

class Accessors {
    private val lock = Any()
    @GuardedBy("lock") @Deprecated("", level = DeprecationLevel.HIDDEN) var a = 0
    @GuardedBy("lock") @Deprecated("", level = DeprecationLevel.HIDDEN) val b = 0
    @GuardedBy("lock") @Deprecated("", level = DeprecationLevel.ERROR) var c = 0
    @GuardedBy("lock") @Deprecated("") var d = 0
    @GuardedBy("lock") @JvmSynthetic var e = 0
    @GuardedBy("lock") @field:JvmSynthetic val f = 0
    @GuardedBy("lock") @get:JvmSynthetic var g = 0
    @GuardedBy("lock") @set:JvmSynthetic var h = 0
    @GuardedBy("lock") @get:Deprecated("", level = DeprecationLevel.HIDDEN) var i = 0
    @GuardedBy("lock") var j = 0
        @Deprecated("", level = DeprecationLevel.HIDDEN) get
    @GuardedBy("lock") var k = 0
        @JvmSynthetic set
    @GuardedBy("lock") @Deprecated("", level = DeprecationLevel.HIDDEN) fun hidden() {}
    @GuardedBy("this") @Deprecated("", level = DeprecationLevel.HIDDEN) fun hiddenThis() {}
    @GuardedBy("missing") @Deprecated("", level = DeprecationLevel.HIDDEN) fun hiddenMissing() {}
    @GuardedBy("lock") @JvmSynthetic fun synthetic() {}
    @GuardedBy("lock") @Deprecated("") fun deprecated() {}

    fun use() {
        hidden(); hiddenThis(); synthetic(); deprecated()
        c++; d++; e++; g++; h++; k++
        println(f)
        synchronized(lock) { hidden(); synthetic(); deprecated(); c++; d++; e++; g++; h++; k++ }
    }
}

class Published {
    private val lock = Any()
    @PublishedApi internal val prop = Any()
    @PublishedApi internal fun function(): Any = lock
    @GuardedBy("prop") private var a = 0
    @GuardedBy("getProp()") private var b = 0
    @GuardedBy("function()") private var c = 0

    fun use() {
        a++; b++; c++
        synchronized(prop) { a++; b++ }
        synchronized(function()) { c++ }
    }
}
