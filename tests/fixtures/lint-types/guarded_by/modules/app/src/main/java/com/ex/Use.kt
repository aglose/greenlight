package com.ex

import androidx.annotation.GuardedBy
import com.ex.lib.Locks
import com.ex.lib.topGuarded
import com.ex.lib.topLock
import com.ex.lib.topVar
import kotlin.concurrent.withLock

class Use : Locks() {
    @GuardedBy("ctorField") private var a = 0
    @GuardedBy("ctorVal") private var b = 0
    @GuardedBy("lock") private var c = 0
    @GuardedBy("getLock()") private var d = 0
    @GuardedBy("varLock") private var e = 0
    @GuardedBy("getVarLock()") private var f = 0
    @GuardedBy("lateLock") private var g = 0
    @GuardedBy("field") private var h = 0
    @GuardedBy("varField") private var i = 0
    @GuardedBy("re") private var j = 0
    @GuardedBy("getRe()") private var k = 0
    @GuardedBy("varRe") private var l = 0
    @GuardedBy("getOwn()") private var m = 0
    @GuardedBy("method()") private var n = 0
    @GuardedBy("inferredId()") private var o = 0
    @GuardedBy("result()") private var p = 0
    @GuardedBy("synthetic()") private var q = 0
    @GuardedBy("jvmNamed()") private var r = 0
    @GuardedBy("internalMethod()") private var s = 0
    @GuardedBy("protectedMethod()") private var t = 0
    @GuardedBy("shared") private var u = 0
    @GuardedBy("sharedField") private var v = 0
    @GuardedBy("this") private var w = 0
    @GuardedBy("missing") private var x = 0

    fun use() {
        a++; b++; c++; d++; e++; f++; g++; h++; i++; j++; k++; l++; m++
        n++; o++; p++; q++; r++; s++; t++; u++; v++; w++; x++
    }

    fun held() {
        synchronized(ctorField) { a++ }
        synchronized(ctorVal) { b++ }
        synchronized(lock) { c++; d++; m++ }
        synchronized(varLock) { e++; f++ }
        synchronized(lateLock) { g++ }
        synchronized(field) { h++ }
        synchronized(varField) { i++ }
        re.withLock { j++; k++ }
        re.lock()
        try { j++; k++ } finally { re.unlock() }
        varRe.withLock { l++ }
        synchronized(own) { m++ }
        synchronized(method()) { n++ }
        synchronized(synthetic()) { q++ }
        synchronized(kotlinNamed()) { r++ }
        synchronized(protectedMethod()) { t++ }
        synchronized(shared) { u++ }
        synchronized(sharedField) { v++ }
        synchronized(this) { w++; guardedThis(); guardedFun() }
    }

    fun other(l: Locks) {
        l.guardedThis(); l.guardedFun(); l.guardedVar(); l.guardedField++; topGuarded()
        synchronized(l) { l.guardedThis(); l.next.guardedThis(); guardedThis() }
        synchronized(l.lock) { l.guardedFun(); l.next.guardedFun() }
        synchronized(l.varLock) { l.guardedVar() }
        synchronized(l.field) { l.guardedField++ }
        synchronized(l.next.varLock) { l.next.guardedVar() }
        synchronized(topLock) { topGuarded() }
        synchronized(topVar) { topGuarded() }
        with(l) { synchronized(lock) { guardedFun() }; synchronized(this) { guardedThis() } }
    }
}
