package com.ex.lib

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantLock

@JvmInline value class Id(val v: String)

open class Locks(@JvmField val ctorField: Any = Any(), val ctorVal: Any = Any()) {
    val lock = Any()
    var varLock = Any()
    lateinit var lateLock: Any
    @JvmField val field = Any()
    @JvmField var varField = Any()
    val re = ReentrantLock()
    var varRe = ReentrantLock()
    val own: Any get() = lock
    val next: Locks get() = this
    internal val internalLock = Any()
    fun method(): Any = lock
    fun inferredId() = Id("")
    fun result(): Result<Int> = Result.success(1)
    @JvmSynthetic fun synthetic(): Any = lock
    @JvmName("jvmNamed") fun kotlinNamed(): Any = lock
    internal fun internalMethod(): Any = lock
    protected fun protectedMethod(): Any = lock
    @GuardedBy("this") fun guardedThis() {}
    @GuardedBy("lock") fun guardedFun() {}
    @GuardedBy("varLock") fun guardedVar() {}
    @GuardedBy("field") @JvmField var guardedField = 0
    companion object {
        val shared = Any()
        @JvmField val sharedField = Any()
    }
}

val topLock = Any()
var topVar = Any()
@GuardedBy("topLock") fun topGuarded() {}
