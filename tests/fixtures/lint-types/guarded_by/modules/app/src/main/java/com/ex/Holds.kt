package com.ex

import androidx.annotation.GuardedBy
import com.ex.lib.Locks

class Holds(private val dep: Locks, private var varDep: Locks) {
    @GuardedBy("dep") private var a = 0
    @GuardedBy("dep.lock") private var b = 0
    @GuardedBy("varDep") private var c = 0

    fun use() {
        a++; b++; c++
        synchronized(dep) { a++ }
        synchronized(dep.lock) { b++ }
        synchronized(varDep) { c++ }
        synchronized(varDep.lock) { c++ }
        synchronized(dep.next.varLock) { c++ }
        val l = dep
        synchronized(l.varLock) { a++ }
    }
}
