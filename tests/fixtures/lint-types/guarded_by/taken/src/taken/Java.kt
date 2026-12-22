// Properties of the project called `java` and `javaClass`, beside the real ones.
package taken.java_names

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

class W1 {
    val java = Any()
    val javaClass = ReentrantLock()
    val javaObjectType = Any()
    val javaPrimitiveType = Any()
    @GuardedBy("java") private var a = 1
    @GuardedBy("javaClass") private var b = 1
    @GuardedBy("javaObjectType") private var c = 1
    @GuardedBy("javaPrimitiveType") private var d = 1
    fun f(o: W1) {
        synchronized(java) { a }
        synchronized(this.java) { a }
        synchronized(o.java) { o.a; a }
        synchronized(javaClass) { b }
        javaClass.withLock { b }
        this.javaClass.withLock { b }
        o.javaClass.withLock { o.b }
        synchronized(javaObjectType) { c }
        synchronized(o.javaObjectType) { o.c }
        synchronized(o.javaPrimitiveType) { o.d }
        synchronized(this.javaPrimitiveType) { d }
    }
}
class W2 {
    @GuardedBy("W2.class") private var a = 1
    @GuardedBy("this") private var b = 1
    fun f(o: W2) {
        synchronized(javaClass) { a; b }
        synchronized(this.javaClass) { a; b }
        synchronized(o.javaClass) { a; b }
        synchronized(this::class) { a }
        synchronized(this::class.java) { a }
        synchronized(o::class.java) { a }
        synchronized(W2::class) { a }
        synchronized(W2::class.java) { a }
        synchronized(W2::class.java as Any) { a }
        synchronized((W2::class.java)) { a }
        synchronized(W2::class.javaObjectType) { a }
        synchronized(W2::class.java.name) { a }
        val c = W2::class.java
        synchronized(c) { a }
        val k = W2::class
        synchronized(k.java) { a }
    }
}
