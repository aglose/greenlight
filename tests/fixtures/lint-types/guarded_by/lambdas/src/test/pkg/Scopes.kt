package test.pkg

import androidx.annotation.GuardedBy
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

open class Base(x: Int) {
    val baseLock = Any()
    @GuardedBy("baseLock") @JvmField var baseField = 0
    @GuardedBy("baseLock") open fun baseFun() = 1
    @GuardedBy("this") open fun baseThis() = 1
}

class Scopes : Base(1) {
    private val lock = Any()
    private val reentrant = ReentrantLock()
    private val inner = Scopes()

    @GuardedBy("lock") private var x = 0
    @GuardedBy("reentrant") private var r = 0
    @GuardedBy("this") private var t = 0
    @GuardedBy("lock") private val map = HashMap<String, Int>()
    @GuardedBy("lock") private val mutableMap = mutableMapOf<String, Int>()
    @GuardedBy("lock") private val concurrent = ConcurrentHashMap<String, Int>()
    @GuardedBy("lock") private val list = ArrayList<Int>()
    @GuardedBy("lock") private fun f() {}
    @GuardedBy("lock") private fun f(x: Int) {}

    fun immediateReceivers() {
        map.computeIfAbsent("") { x }
        mutableMap.computeIfAbsent("") { x }
        concurrent.computeIfAbsent("") { x }
        mutableMap.forEach { k, v -> println(x) }
        mutableMap.forEach { (k, v) -> println(x) }
        mutableMap.entries.forEach { println(x) }
        mutableMap.merge("", x) { a, b -> a + b }
        list.replaceAll { x }
        this.map.computeIfAbsent("") { x }
        map.computeIfAbsent("", { x })
        map.computeIfAbsent("", ::len)
        list.iterator().forEachRemaining { x }
        synchronized(lock) { map.computeIfAbsent("") { x } }
    }

    private fun len(s: String) = 1

    fun noBlock() {
        synchronized(lock, ::f)
        x++
        synchronized(lock) label@{ x++ }
        reentrant.withLock label@{ r++ }
        reentrant.withLock(::f)
        reentrant.withLock(fun() { r++ })
        synchronized(lock, fun() { x++ })
    }

    fun locksThatDoNotResolve() {
        r++
        reentrant.tryLock(1, TimeUnit.SECONDS)
        r++
        locks()[0].lock()
        (reentrant).lock()
        makeLock().lock()
        this.makeLock().lock()
        makeLock().tryLock( 1 ,TimeUnit.SECONDS)
        ReentrantLock().lock()
        try {
            r++
        } finally {
            makeLock().unlock()
        }
        makeLock().withLock { r++ }
        listOf(reentrant).forEach { it.lock() }
    }

    private fun makeLock() = ReentrantLock()
    private fun locks() = listOf(ReentrantLock())

    fun labels() {
        listOf(1).forEach {
            synchronized(this@Scopes.lock) { x++ }
            synchronized(lock) { this@Scopes.x++ }
            synchronized(this@Scopes) { this@Scopes.t++ }
            this@Scopes.x++
        }
        with(lock) {
            synchronized(this@Scopes.lock) { x++ }
            synchronized(lock) { this@Scopes.x++ }
            synchronized(this) { x++ }
            synchronized(this@Scopes) { t++ }
        }
        apply {
            synchronized(this@Scopes.lock) { x++ }
            synchronized(lock) { this@Scopes.x++ }
            synchronized(this.lock) { this@Scopes.x++ }
            synchronized(this) { t++ }
            synchronized(this@apply) { t++ }
            synchronized(this@apply.lock) { x++ }
            synchronized(lock) { this@apply.x++ }
        }
        synchronized(lock) { with(inner) { x++ } }
        synchronized(this.inner.lock) { inner.x++ }
        synchronized(inner.lock) { this.inner.x++ }
        synchronized(this.inner.inner.lock) { inner.inner.x++ }
        synchronized(inner.inner.lock) { inner.inner.x++ }
        synchronized(inner . lock) { inner.x++ }
        synchronized(inner.lock) {
            inner
                .x++
            (inner).x++
            inner!!.x++
            inner?.x
        }
    }

    fun Scopes.ext() {
        x++
        synchronized(lock) { x++ }
        synchronized(this) { t++ }
        synchronized(this@Scopes) { t++ }
        synchronized(this@ext.lock) { x++ }
        synchronized(this@Scopes.lock) { x++ }
    }

    override fun baseFun(): Int {
        super.baseFun()
        super.baseField++
        baseField++
        baseFun()
        synchronized(baseLock) {
            super.baseFun()
            super.baseField++
            baseField++
            super.baseThis()
        }
        synchronized(this) { super.baseThis(); baseThis() }
        return 1
    }

    fun initOnly() {
        class Local {
            init { println(x) }
        }
    }

    fun ctorOnly() {
        class Local(val a: Int = x)
    }

    fun plainCtorParameter() {
        class Local(a: Int = x) { val b = x; fun f() = x }
        x
    }

    fun bodyOfLocal() {
        class Local : Base(x) {
            val a = x
            var b = 0
                get() = x
            constructor(s: String) : super(x) { x++ }
            fun f(y: Int = x) = x
            inner class Inner { fun g() = x }
        }
        fun local(y: Int = x) = x
        x
    }

    fun bodyOfObject() {
        val o = object : Runnable {
            val a = x
            val b by lazy { x }
            init { x++ }
            var c = 0
                get() = x
            override fun run() { x++ }
            fun f(y: Int = x) = x
        }
        x
    }

    fun superArgument() {
        object : Base(x) {}
    }

    fun localSuperArgument() {
        class Local : Base(x)
    }

    fun delegate() {
        val z by lazy { x }
        println(z)
    }

    fun order(b: Boolean) {
        do {
            r++
        } while (reentrant.tryLock())
    }

    fun order2(b: Boolean) {
        r++.also { reentrant.lock() }
        r++
    }

    fun order3(b: Boolean) {
        val y = if (b) reentrant.lock() else r++
        r++
    }

    fun secondLambda() {
        val run = Runnable {
            r++
            reentrant.lock()
            r++
        }
        r++
    }

    fun invokes() {
        val block = { x }
        block();
        { x }();
        (fun() { x++ })()
        run { list[x] }
        list[x]
        list[0] = x
        x.toString().length
        "a" to x
        x to x
        x until x
    }

    @Suppress("GuardedBy")
    fun suppressed() {
        x++
    }

    fun suppressedStatement() {
        @Suppress("GuardedBy")
        val y = x
        //noinspection GuardedBy
        x++
    }
}

fun Scopes.topExt() {
    baseField++
    this.baseField++
    baseFun()
    synchronized(this) { baseThis() }
    synchronized(baseLock) { baseField++; this.baseFun(); this@topExt.baseFun() }
}

fun top(s: Scopes, b: Base) {
    s.baseField++
    b.baseFun()
    s.baseFun()
    synchronized(s) { s.baseThis() }
    synchronized(b) { b.baseThis() }
    synchronized(s) { b.baseThis() }
    if (b is Scopes) synchronized(b) { b.baseThis() }
}

val lambda: Scopes.() -> Unit = { baseFun() }

class Synced {
    @GuardedBy("this") private var x = 0

    @Synchronized fun a() { x++ }
    @Synchronized fun a2() { val l = { x++ } }
    @Synchronized fun a3(o: Synced) { o.x++; o.a() }
    @Synchronized fun Synced.a4() { x++; this.x++; this@Synced.x++ }

    companion object {
        @GuardedBy("Synced.class") private var y = 0
        @JvmStatic fun b() { y++ }
        @JvmStatic @Synchronized fun c() { y++ }
        @Synchronized fun d() { y++ }
        @JvmStatic @GuardedBy("missing") fun e() { y++ }
        @JvmStatic fun f(x: Int = y) { }
    }
}
