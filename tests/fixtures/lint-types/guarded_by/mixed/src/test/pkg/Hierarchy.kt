package test.pkg

import androidx.annotation.GuardedBy

open class Top {
    private val lock = Any()
    @JvmField protected val shared = Any()
    @GuardedBy("lock") private var hidden = 0
    @GuardedBy("shared") protected open var visible = 0
    @GuardedBy("shared") open fun f() {}
    @GuardedBy("shared") open fun g() {}
    @GuardedBy("this") open fun h() {}
    @GuardedBy("Top.class") protected fun k() {}

    open fun use(o: Top) {
        hidden++
        o.hidden++
        f(); g(); h(); k()
        synchronized(lock) { hidden++; o.hidden++ }
        synchronized(o.lock) { hidden++; o.hidden++ }
        synchronized(shared) { f(); o.f() }
    }

    companion object : Runnable {
        @GuardedBy("this") private var c = 0
        private val companionLock = Any()
        @GuardedBy("companionLock") private var d = 0
        @GuardedBy("companionLock") private fun e() {}

        override fun run() { c++; d++; e(); synchronized(companionLock) { d++; e() }; synchronized(this) { c++ } }
    }

    fun companions() {
        d++
        e()
        Top.d++
        Companion.d++
        Top.Companion.e()
        synchronized(companionLock) { d++; e(); Top.d++; Companion.e() }
        synchronized(Top.companionLock) { d++; e() }
        synchronized(Companion.companionLock) { d++; e() }
    }
}

open class Middle : Top() {
    private val lock = Any()
    @GuardedBy("lock") private var hidden = 0
    override fun f() { super.f() }
    @GuardedBy("lock") override fun g() { super.g(); hidden++ }
    override var visible = 1

    fun use() {
        hidden++
        f(); g(); h(); k()
        visible++
        synchronized(lock) { hidden++; g() }
        synchronized(shared) { super.f(); super.g(); g() }
        synchronized(this) { h(); super.h() }
        synchronized(Top::class.java) { k() }
        synchronized(Middle::class.java) { k() }
        synchronized(Any::class.java) { k() }
        synchronized(String::class.java) { k() }
    }

    inner class In {
        private val lock = Any()
        @GuardedBy("lock") private var hidden = 0
        @GuardedBy("Middle.lock") private var outer = 0
        @GuardedBy("Middle.this") private var outerThis = 0

        fun use() {
            hidden++
            this@Middle.hidden++
            h()
            synchronized(lock) { hidden++; this@Middle.hidden++; outer++ }
            synchronized(this@Middle.lock) { hidden++; this@Middle.hidden++; outer++; g() }
            synchronized(this) { h(); outerThis++ }
            synchronized(this@Middle) { h(); outerThis++; this@Middle.h() }
        }

        inner class Deep {
            fun use() {
                hidden++
                this@In.hidden++
                this@Middle.hidden++
                synchronized(this@In) { outerThis++ }
                synchronized(this@Middle) { outerThis++; h() }
                synchronized(lock) { hidden++ }
            }
        }
    }

    object Nested {
        private val lock = Any()
        @GuardedBy("lock") private var hidden = 0
        fun use(m: Middle) {
            hidden++
            Nested.hidden++
            m.hidden++
            synchronized(lock) { hidden++; m.hidden++; Nested.hidden++ }
            synchronized(m.lock) { hidden++; m.hidden++ }
            synchronized(Nested.lock) { hidden++ }
            synchronized(Middle.Nested.lock) { hidden++; m.g() }
        }
    }
}

fun outside(t: Top, m: Middle, ms: List<Middle>, n: Middle?) {
    t.f(); m.f(); m.g(); m.h()
    synchronized(m) { m.h(); t.h() }
    synchronized(t) { t.h(); m.h() }
    ms.forEach { it.g() }
    ms.forEach { synchronized(it) { it.h() } }
    ms.forEach { a -> ms.forEach { b -> synchronized(a) { a.h(); b.h() } } }
    n?.h()
    n!!.h()
    n?.let { synchronized(it) { it.h(); n.h() } }
    if (n != null) synchronized(n) { n.h() }
    (t as Middle).g()
    if (t is Middle) t.g()
    (t as? Middle)?.g()
    ms.first().g()
    ms[0].g()
    ms.single { it === m }.h()
    Middle().g()
    Middle().apply { g() }.h()
    val made = Middle().also { it.h() }
    synchronized(made) { made.h() }
    var late: Middle = made
    synchronized(late) { late.h() }
    late = m
    listOf(m::g, m::h, Middle::f, t::f)
    run(m::g)
}

enum class Level {
    LOW { override fun raise() { count++; synchronized(lock) { count++ } } },
    HIGH { override fun raise() { shared++ } };

    protected val lock = Any()
    @GuardedBy("lock") protected var count = 0
    abstract fun raise()

    companion object {
        private val shareLock = Any()
        @GuardedBy("shareLock") @JvmStatic protected var shared = 0
        fun all() = values().forEach { it.count++; synchronized(it.lock) { it.count++ } }
        fun share() = synchronized(shareLock) { shared++ }
    }
}

private val fileLock = Any()
@GuardedBy("fileLock") private var fileState = 0
@GuardedBy("fileLock") private fun fileFun() = fileState
private val fileComputed get() = fileState
private val fileInit = fileState + fileFun()
@Synchronized private fun fileSynchronized() = fileState
private fun fileUse() {
    fileState++
    fileFun()
    synchronized(fileLock) { fileState++; fileFun() }
    test.pkg.fileFun()
    synchronized(fileLock) { Runnable { fileState++ }.run() }
}

class Param<L : Any>(private val lock: L, private val items: Array<Param<L>>) {
    @GuardedBy("lock") private var x: L? = null
    @GuardedBy("this") private var y: L? = null

    fun use(p: Param<L>, q: Param<*>) {
        x = null
        synchronized(lock) { x = null }
        synchronized(p.lock) { p.x = null; x = null }
        synchronized(q) { q.y; p.y }
        for (i in items) { i.x = null; synchronized(i) { i.y = null } }
        items.forEach { synchronized(it.lock) { it.x = null } }
        items[0].x = null
    }

    fun Param<L>.member() { x = null; this.x = null; this@Param.x = null; this@member.x = null }
    fun String.onString() { x = null; synchronized(lock) { x = null; this@Param.x = null } }
    val String.prop: L? get() = synchronized(lock) { x }
    val String.unsafeProp: L? get() = x
}
