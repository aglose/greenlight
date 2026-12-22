package test.pkg.arr

import test.pkg.arr.inner.GuardedBy as G

class A {
    private val lock = Any()
    @field:G("lock") private var b = 0
    @G(value = "lock") fun c() {}
    @G("lock", 3) fun d() {}
    @G(n = 3, value = "lock") fun e() {}
    @G("missing") fun f() {}
    @G(n = 3) fun g() {}
    @G("lock") private var p = 0
    fun use() { b++; c(); d(); e(); f(); g(); p++ }
}
typealias Guard = androidx.annotation.GuardedBy
class A2 {
    private val lock = Any()
    @Guard("lock") private var b = 0
    @Guard("missing") private var c = 0
    fun use() { b++; c++ }
}
