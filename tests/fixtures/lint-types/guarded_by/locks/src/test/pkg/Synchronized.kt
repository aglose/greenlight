package test.pkg

import com.google.errorprone.annotations.concurrent.GuardedBy

object Holder {
    val lock = Any()
    @GuardedBy("this") private var byThis = 0
    @GuardedBy("lock") private var byLock = 0
    @GuardedBy("Holder.lock") private var byHolderLock = 0
    @GuardedBy("Holder.this") private var byHolderThis = 0
    @GuardedBy("Holder.class") private var byHolderClass = 0

    fun f() {
        synchronized(this) { byThis++; byLock++; byHolderLock++; byHolderThis++; byHolderClass++ }
        synchronized(Holder) { byThis++; byLock++; byHolderLock++; byHolderThis++; byHolderClass++ }
        synchronized(lock) { byThis++; byLock++; byHolderLock++; byHolderThis++; byHolderClass++ }
        synchronized(Holder.lock) { byThis++; byLock++; byHolderLock++; byHolderThis++; byHolderClass++ }
        synchronized(Holder::class.java) { byThis++; byLock++; byHolderLock++; byHolderThis++; byHolderClass++ }
        synchronized(javaClass) { byThis++; byLock++; byHolderLock++; byHolderThis++; byHolderClass++ }
    }
}

open class Sync(private val ctorLock: Any, @GuardedBy("ctorLock") private var byCtorLock: Int, plainLock: Any) {
    private val lock = Any()
    private val other = Any()
    var varLock = Any()
    private var privVarLock = Any()
    val getterLock: Any get() = lock
    val lazyLock by lazy { Any() }
    internal val internalLock = Any()
    @JvmField val fieldLock = Any()
    lateinit var lateLock: Any
    private val `quoted lock` = Any()

    @GuardedBy("lock") private var x = 0
    @GuardedBy("this") private var t = 0
    @GuardedBy("varLock") private var byVar = 0
    @GuardedBy("privVarLock") private var byPrivVar = 0
    @GuardedBy("getterLock") private var byGetter = 0
    @GuardedBy("lazyLock") private var byLazy = 0
    @GuardedBy("internalLock") private var byInternal = 0
    @GuardedBy("fieldLock") private var byField = 0
    @GuardedBy("lateLock") private var byLate = 0
    @GuardedBy("quoted lock") private var byQuoted = 0
    @GuardedBy("plainLock") private var byPlain = 0

    fun forms(o: Sync) {
        synchronized(lock) { x++ }
        synchronized(this.lock) { x++ }
        synchronized(this@Sync.lock) { x++ }
        synchronized((lock)) { x++ }
        synchronized(other) { x++ }
        synchronized(o.lock) { x++ }
        synchronized(o.lock) { o.x++ }
        synchronized(lock) { o.x++ }
        synchronized(lock) { this.x++ }
        synchronized(lock) { this@Sync.x++ }
        synchronized(lock!!) { x++ }
        synchronized(lock as Any) { x++ }
        synchronized(lock, { x++ })
        synchronized(lock = lock, block = { x++ })
        synchronized(block = { x++ }, lock = lock)
        kotlin.synchronized(lock) { x++ }
        val r = synchronized(lock) { x }
        synchronized(other) { synchronized(lock) { x++ } }
        synchronized(lock) { synchronized(other) { x++ } }
        synchronized(lock) { }
        x++
        synchronized(this) { t++ }
        synchronized(this@Sync) { t++ }
        synchronized(o) { t++ }
        synchronized(o) { o.t++ }
        synchronized(this) { o.t++ }
        synchronized(this) { this.t++ }
        synchronized(this) { this@Sync.t++ }
        synchronized(this@Sync) { this@Sync.t++ }
        synchronized(lock) { t++ }
        synchronized(this) { x++ }
        synchronized(ctorLock) { byCtorLock++ }
        synchronized(this.ctorLock) { byCtorLock++ }
        synchronized(lock) { byCtorLock++ }
        synchronized(varLock) { byVar++ }
        synchronized(this.varLock) { byVar++ }
        synchronized(privVarLock) { byPrivVar++ }
        synchronized(getterLock) { byGetter++ }
        synchronized(lazyLock) { byLazy++ }
        synchronized(internalLock) { byInternal++ }
        synchronized(fieldLock) { byField++ }
        synchronized(lateLock) { byLate++ }
        synchronized(`quoted lock`) { byQuoted++ }
        synchronized(Any()) { x++ }
        synchronized("") { x++ }
        synchronized(Sync::class.java) { x++; t++ }
        synchronized(o.lock) { synchronized(lock) { o.x++; x++ } }
        synchronized(x) { x++ }
        synchronized(if (o == this) lock else other) { x++ }
    }

    fun aliases(o: Sync) {
        val l = lock
        synchronized(l) { x++ }
        var m = lock
        synchronized(m) { x++ }
        val me = this
        synchronized(me) { t++ }
        synchronized(me) { me.t++ }
        synchronized(me.lock) { me.x++ }
        var you = o
        synchronized(you) { you.t++ }
        synchronized(you.lock) { you.x++ }
        with(o) { synchronized(lock) { x++ } }
        with(o) { synchronized(this) { t++ } }
        with(o) { synchronized(this.lock) { x++ } }
        o.apply { synchronized(lock) { x++ } }
    }

    @Synchronized
    fun sync(o: Sync) {
        t++
        x++
        this.t++
        this@Sync.t++
        o.t++
        synchronized(lock) { t++; x++ }
    }

    @GuardedBy("lock")
    fun held() {
        x++
        this.x++
        t++
        val l = { x++ }
        held()
    }

    @GuardedBy("this")
    private fun heldThis() {
        t++
        x++
        heldThis()
    }

    @get:Synchronized
    @set:Synchronized
    var prop: Int
        get() = t
        set(value) {
            t = value
        }

    val synced: Int
        @Synchronized get() = t

    inner class Inner {
        private val lock = Any()
        fun f() {
            synchronized(lock) { x++ }
            synchronized(this@Sync.lock) { x++ }
            synchronized(this) { t++ }
            synchronized(this@Sync) { t++ }
            synchronized(this@Sync) { this@Sync.t++ }
            synchronized(other) { x++ }
        }

        @Synchronized
        fun g() {
            t++
        }
    }

    inner class Inner2 {
        fun f() {
            synchronized(lock) { x++ }
            synchronized(this@Sync.lock) { this@Sync.x++ }
        }
    }

    class Nested(val outer: Sync) {
        fun f() {
            synchronized(outer) { outer.t++ }
            synchronized(outer.lock) { outer.x++ }
            synchronized(this) { outer.t++ }
        }
    }

    fun anonymous() {
        object : Runnable {
            override fun run() {
                synchronized(this) { t++ }
                synchronized(this@Sync) { t++ }
                synchronized(lock) { x++ }
            }
        }
    }

    companion object {
        private val staticLock = Any()
        @GuardedBy("staticLock") private var s = 0
        @GuardedBy("Sync.staticLock") private var s2 = 0
        @GuardedBy("Sync.class") private var s3 = 0

        fun f() {
            synchronized(staticLock) { s++; s2++ }
            synchronized(Sync::class.java) { s3++ }
            synchronized(this) { s++; s2++; s3++ }
            synchronized(Sync) { s++; s2++; s3++ }
            synchronized(Companion) { s++; s2++; s3++ }
            s++
            s2++
            s3++
        }

        @Synchronized
        fun g() {
            s3++
        }

        @JvmStatic
        @Synchronized
        fun h() {
            s3++
        }
    }

    fun fromInstance() {
        synchronized(staticLock) { s++ }
        synchronized(Sync.staticLock) { s++ }
        s++
    }
}

class SubSync : Sync(1, 2, 3) {
    @GuardedBy("fieldLock") private var inherited = 0
    @GuardedBy("internalLock") private var inherited2 = 0
    @GuardedBy("lock") private var hidden = 0

    fun f() {
        synchronized(fieldLock) { inherited++; inherited2++ }
        synchronized(internalLock) { inherited++; inherited2++ }
        synchronized(super.fieldLock) { inherited++; inherited2++ }
        inherited++
    }
}

private val topLock = Any()

@GuardedBy("topLock")
private var top = 0

@GuardedBy("topLock")
private fun topFun() {
    top++
}

fun topUse() {
    top++
    topFun()
    synchronized(topLock) {
        top++
        topFun()
    }
}

@Synchronized
fun topSync() {
    top++
}
