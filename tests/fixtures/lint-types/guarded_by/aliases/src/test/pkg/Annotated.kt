package test.pkg

import android.annotation.SuppressLint
import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

class Annotated {
    private val lock = Any()
    private val re = ReentrantLock()

    @GuardedBy("lock")
    private var count = 0

    @GuardedBy("re")
    private var other = 0

    fun annotatedSync() {
        synchronized(lock) @Suppress("Foo") { count++ }
    }

    fun annotatedSync2() {
        synchronized(lock, @Suppress("Foo") { count++ })
    }

    fun annotatedWithLock() {
        re.withLock @Suppress("Foo") { other++ }
    }

    fun annotatedRun() {
        synchronized(lock) {
            run @Suppress("Foo") { count++ }
            run @SuppressLint("Foo") l@{ count++ }
            run l@ @SuppressLint("Foo") { count++ }
            later @Suppress("Foo") { count++ }
            listOf(1).forEach @Suppress("Foo") { count++ }
        }
    }

    fun annotatedExpr() {
        @Suppress("Foo") count = 1
        @Suppress("Foo")
        synchronized(lock) { count = 1 }
        val x = @Suppress("Foo") count
        val y = (@Suppress("Foo") count) + 1
        synchronized(@Suppress("Foo") lock) { count = x + y }
    }

    fun parens() {
        synchronized((lock)) { count = 1 }
        synchronized(lock) { (count) }
        (count)
        (count).toString()
        ((count)).toString()
        (count) + 1
        (re).withLock { other++ }
        (this.re).withLock { other++ }
        synchronized(((lock))) { count = 1 }
        synchronized(lock, ({ count = 1 }))
        re.withLock(({ other = 1 }))
        (re).lock()
        try { other++ } finally { (re).unlock() }
    }

    fun parenAssign() {
        (count) = 1
        (this).count = 1
        (this.count)++
        ++(count)
        (this).count.toString()
        (this).count.inc().toString()
    }

    fun later(block: () -> Unit) = block()
}

class Holder {
    @GuardedBy("this")
    var inner: Holder? = null

    @GuardedBy("this")
    var v = 0

    @GuardedBy("this")
    fun get() = 1
}

class Parens(val h: Holder) {
    fun a() {
        (h).v
        (h.inner)?.v
        (h.inner)!!.v
        ((h).inner)?.get()
        (h).get()
        h.inner!!.inner!!.v
        (h.inner as Holder).v
        (h.inner ?: h).v
        (if (true) h.inner else h)?.v
        h.inner?.let { it.v }
        h.inner?.apply { v = 1; get() }
    }

    fun b() {
        synchronized(h) {
            (h).v
            h.inner?.v
            (h.inner)?.v
            (h).get()
            h.get()
            h.run { v }
            h.apply { v = 2 }
            with(h) { v = 3 }
            h.let { it.v = 4 }
            h.also { h.v = 4 }
        }
        with(h) { synchronized(this) { v = 1 } }
        h.apply { synchronized(h) { v = 1 } }
        h.apply { synchronized(this@apply) { v = 1 } }
        h.apply { synchronized(this@Parens) { v = 1 } }
        h.let { synchronized(it) { it.v = 1 } }
        h.let { x -> synchronized(x) { x.v = 1 } }
        h.let { x -> synchronized(h) { x.v = 1 } }
    }
}
