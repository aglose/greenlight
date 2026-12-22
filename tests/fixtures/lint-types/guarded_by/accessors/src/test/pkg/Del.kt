package del

import androidx.annotation.GuardedBy

private val a: Any by lazy { 1 }
@GuardedBy("getA()") private var b = 1
@GuardedBy("DelKt.getA()") private var b2 = 1
@GuardedBy("a") private var b3 = 1
@GuardedBy("DelKt.class") private var c by lazy { 1 }
fun u() { a; b; b2; b3; c; synchronized(a) { b; b2; b3 } }
class D { private val a: Any by lazy { 1 }; @GuardedBy("getA()") private var b = 1; @GuardedBy("D.getA()") private var b2 = 1; @GuardedBy("this.getA()") private var b3 = 1; @GuardedBy("a") private var b4 = 1; @GuardedBy("this") private val c by lazy { 1 }; @GuardedBy("getC()") private var b5 = 1; @GuardedBy("this") val d by lazy { 1 }; private var e: Any by java.util.concurrent.atomic.AtomicReference<Any>(); @GuardedBy("setE()") private var b6 = 1; @GuardedBy("getE()") private var b7 = 1; private val pr = 1; @GuardedBy("getPr()") private var b8 = 1; private val pg get() = 1; @GuardedBy("getPg()") private var b9 = 1; private val isX by lazy { true }; @GuardedBy("isX()") private var b10 = 1
    @get:GuardedBy("this") private val f by lazy { 1 }
    @delegate:GuardedBy("this") private val g by lazy { 1 }
    @field:GuardedBy("this") private val h by lazy { 1 }
    fun u() { a; b; b2; b3; b4; b5; b6; b7; b8; b9; b10; c; d; f; g; h; synchronized(a) { b; b2; b3; b4 }; synchronized(this) { b; b2; c; d; f; g; h } }
    companion object { private val z by lazy { Any() }; @GuardedBy("getZ()") private var y = 1; @GuardedBy("D.getZ()") private var y2 = 1; @GuardedBy("this") private var y3 by lazy { 1 }; fun u() { z; y; y2; y3; synchronized(z) { y; y2 } } }
    @GuardedBy("getZ()") private var y = 1; @GuardedBy("D.getZ()") private var y2 = 1; @GuardedBy("Companion.getZ()") private var y4 = 1
}
object Od { private val a by lazy { Any() }; @GuardedBy("getA()") private var b = 1; @GuardedBy("this") private val c by lazy { 1 }; fun u() { a; b; c; synchronized(a) { b } } }
private val String.ext by Ext()
class Ext { operator fun getValue(t: Any?, p: Any?): Any = 1 }
