package test.pkg.vararg

annotation class GuardedBy(vararg val value: String)

class V {
    private val lock = Any()
    @field:GuardedBy("lock") private var b = 0
    @GuardedBy(value = ["lock"]) fun c() {}
    @GuardedBy("lock") fun d() {}
    @GuardedBy("missing") fun e() {}
    @GuardedBy("lock", "missing") fun g() {}
    @GuardedBy(*arrayOf("lock")) fun h() {}
    @GuardedBy() fun i() {}
    fun use() { b++; c(); d(); e(); g(); h(); i() }
}
