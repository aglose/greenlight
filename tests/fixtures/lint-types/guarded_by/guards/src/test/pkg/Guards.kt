package test.pkg

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock

const val LOCK_NAME = "lock"

class OtherClass {
    companion object {
        val otherLock = Any()
        @JvmField val otherField = Any()
        fun otherMethod() = Any()
    }
    val instance = Any()
}

object OtherObject {
    val objectLock = Any()
}

open class Guards {
    val lock = Any()
    val foo = Guards2()

    fun lockMethod() = lock
    fun overloaded() = lock
    fun overloaded(x: Int) = lock

    @GuardedBy("this") private var a01 = 0
    @GuardedBy("Guards.this") private var a02 = 0
    @GuardedBy("test.pkg.Guards.this") private var a03 = 0
    @GuardedBy("Guards.class") private var a04 = 0
    @GuardedBy("test.pkg.Guards.class") private var a05 = 0
    @GuardedBy("class") private var a06 = 0
    @GuardedBy("itself") private var a07 = 0
    @GuardedBy("this.itself") private var a08 = 0
    @GuardedBy("lock") private var a09 = 0
    @GuardedBy("this.lock") private var a10 = 0
    @GuardedBy("Guards.lock") private var a11 = 0
    @GuardedBy("Guards.this.lock") private var a12 = 0
    @GuardedBy("lockMethod()") private var a13 = 0
    @GuardedBy("this.lockMethod()") private var a14 = 0
    @GuardedBy("Guards.lockMethod()") private var a15 = 0
    @GuardedBy("overloaded()") private var a16 = 0
    @GuardedBy("getLock()") private var a17 = 0
    @GuardedBy("foo.bar") private var a18 = 0
    @GuardedBy("this.foo.bar") private var a19 = 0
    @GuardedBy("OtherClass.otherLock") private var a20 = 0
    @GuardedBy("OtherClass.otherField") private var a21 = 0
    @GuardedBy("OtherClass.instance") private var a22 = 0
    @GuardedBy("OtherClass.this") private var a23 = 0
    @GuardedBy("OtherClass.class") private var a24 = 0
    @GuardedBy("OtherClass.otherMethod()") private var a25 = 0
    @GuardedBy("OtherObject.objectLock") private var a26 = 0
    @GuardedBy("OtherObject.class") private var a27 = 0
    @GuardedBy("OtherObject.INSTANCE") private var a28 = 0
    @GuardedBy("OtherObject") private var a29 = 0
    @GuardedBy("companionLock") private var a30 = 0
    @GuardedBy("Companion.companionLock") private var a31 = 0
    @GuardedBy("Guards.Companion.companionLock") private var a32 = 0
    @GuardedBy("Guards.companionLock") private var a33 = 0
    @GuardedBy("Companion") private var a34 = 0
    @GuardedBy("Companion.this") private var a35 = 0
    @GuardedBy("Companion.class") private var a36 = 0
    @GuardedBy("") private var a37 = 0
    @GuardedBy(" lock") private var a38 = 0
    @GuardedBy("lock ") private var a39 = 0
    @GuardedBy(LOCK_NAME) private var a40 = 0
    @GuardedBy("lo" + "ck") private var a41 = 0
    @GuardedBy("$LOCK_NAME") private var a42 = 0
    @GuardedBy(value = "lock") private var a43 = 0
    @GuardedBy("Lock.class") private var a44 = 0
    @GuardedBy("String.class") private var a45 = 0
    @GuardedBy("a09") private var a46 = 0
    @GuardedBy("a47") private var a47 = 0
    @GuardedBy("privateLock") private var a48 = 0
    @GuardedBy("missing()") private var a49 = 0
    @GuardedBy("privateMethod()") private var a50 = 0
    @GuardedBy("privateLock") @get:GuardedBy("lock") private var a51 = 0
    @GuardedBy("topLock") private var a52 = 0
    @GuardedBy("GuardsKt.topLock") private var a53 = 0
    @GuardedBy("GuardsKt.class") private var a54 = 0
    @GuardedBy("Guards.missing") private var a55 = 0
    @GuardedBy("Missing.lock") private var a56 = 0
    @GuardedBy("companionMethod()") private var a57 = 0
    @GuardedBy("Guards.companionMethod()") private var a58 = 0
    @GuardedBy("staticMethod()") private var a59 = 0
    @GuardedBy("CONST") private var a60 = 0
    @GuardedBy("hashCode()") private var a61 = 0
    @GuardedBy("toString()") private var a62 = 0
    @field:GuardedBy("missing") private var a63 = 0
    @get:GuardedBy("missing") var a64 = 0
    @set:GuardedBy("missing") var a65 = 0
    @get:GuardedBy("lock") @set:GuardedBy("lock") var a66 = 0
    var a67: Int
        @GuardedBy("missing") get() = 0
        @GuardedBy("missing") set(value) {}
    @GuardedBy("missing") val a68 get() = 0
    @GuardedBy("missing") val a69 by lazy { 0 }
    @GuardedBy("missing") lateinit var a70: String
    @GuardedBy("missing") @JvmField var a71 = 0
    @GuardedBy("missing")
    /** doc */
    private var a72 = 0
    /** doc */
    @GuardedBy("missing") private var a73 = 0
    // comment
    @GuardedBy("missing") private var a74 = 0
    @GuardedBy("missing") private val a75: Int
    init { a75 = 1 }
    @GuardedBy("missing") internal val a76 = 0
    private val privateLock = Any()
    private fun privateMethod() = Any()

    @GuardedBy("missing") fun f1() {}
    @GuardedBy("missing") private fun f2() {}
    @GuardedBy("missing") internal fun f3() {}
    @GuardedBy("missing") open fun f4() {}
    @GuardedBy("missing") suspend fun f5() {}
    @GuardedBy("missing") fun <T> T.f6() {}
    @GuardedBy("missing")
    fun f7() {}
    /** doc */
    @GuardedBy("missing")
    fun f8() {}
    @GuardedBy("itself") fun f9() {}
    @GuardedBy("varLock") fun f10() {}
    @JvmName("other") @GuardedBy("missing") fun f11() {}
    var varLock = Any()

    companion object {
        val companionLock = Any()
        const val CONST = "x"
        fun companionMethod() = Any()
        @JvmStatic fun staticMethod() = Any()

        @GuardedBy("this") private var b01 = 0
        @GuardedBy("Guards.this") private var b02 = 0
        @GuardedBy("Companion.this") private var b03 = 0
        @GuardedBy("Guards.Companion.this") private var b04 = 0
        @GuardedBy("Guards.class") private var b05 = 0
        @GuardedBy("companionLock") private var b06 = 0
        @GuardedBy("lock") private var b07 = 0
        @GuardedBy("Guards.lock") private var b08 = 0
        @GuardedBy("companionMethod()") private var b09 = 0
        @GuardedBy("Guards.companionLock") private var b10 = 0
        @GuardedBy("this.companionLock") private var b11 = 0
        @GuardedBy("Other.this") private var b12 = 0
        @GuardedBy("missing") private var b13 = 0
        @GuardedBy("this") fun g1() {}
        @GuardedBy("Guards.this") fun g2() {}
        @GuardedBy("Guards.class") fun g3() {}
        @GuardedBy("companionLock") fun g4() {}
        @GuardedBy("lock") fun g5() {}
        @GuardedBy("missing") fun g6() {}
        @GuardedBy("this") @JvmStatic fun g7() {}
        @GuardedBy("companionMethod()") fun g8() {}
        @GuardedBy("this") var b14 = 0
        @GuardedBy("companionLock") var b15 = 0
        @get:GuardedBy("companionLock") @set:GuardedBy("companionLock") var b16 = 0
    }

    inner class Inner {
        @GuardedBy("this") private var c01 = 0
        @GuardedBy("Inner.this") private var c02 = 0
        @GuardedBy("Guards.this") private var c03 = 0
        @GuardedBy("lock") private var c04 = 0
        @GuardedBy("Guards.this.lock") private var c05 = 0
        @GuardedBy("Guards.lock") private var c06 = 0
        @GuardedBy("Inner.class") private var c07 = 0
        @GuardedBy("Guards.class") private var c08 = 0
        @GuardedBy("companionLock") private var c09 = 0
        @GuardedBy("lockMethod()") private var c10 = 0
        @GuardedBy("this.lock") private var c11 = 0
        @GuardedBy("Inner.lock") private var c12 = 0
        @GuardedBy("companionMethod()") private var c13 = 0
    }

    class Nested {
        @GuardedBy("Guards.this") private var d01 = 0
        @GuardedBy("lock") private var d02 = 0
        @GuardedBy("companionLock") private var d03 = 0
        @GuardedBy("Guards.class") private var d04 = 0
        @GuardedBy("Nested.class") private var d05 = 0
        @GuardedBy("Guards.this.lock") private var d06 = 0
        @GuardedBy("Guards.lock") private var d07 = 0
        @GuardedBy("lockMethod()") private var d08 = 0
        @GuardedBy("Guards.companionLock") private var d09 = 0
        @GuardedBy("staticMethod()") private var d10 = 0
        @GuardedBy("Guards.Nested.class") private var d11 = 0
    }

    val anonymous = object : Runnable {
        private val anonLock = Any()
        @GuardedBy("anonLock") private var e01 = 0
        @GuardedBy("lock") private var e02 = 0
        @GuardedBy("this") private var e03 = 0
        @GuardedBy("Guards.this") private var e04 = 0
        @GuardedBy("missing") private var e05 = 0
        @GuardedBy("missing") override fun run() {}
    }

    fun local() {
        class Local {
            val l = Any()
            @GuardedBy("l") private var h01 = 0
            @GuardedBy("lock") private var h02 = 0
            @GuardedBy("missing") private var h03 = 0
        }
        @GuardedBy("missing") var v = 0
        @GuardedBy("missing") fun g() {}
    }
}

class Guards2 {
    val bar = Any()
}

class Derived : Guards() {
    @GuardedBy("lock") private var a = 0
    @GuardedBy("privateLock") private var b = 0
    @GuardedBy("Guards.lock") private var c = 0
    @GuardedBy("Derived.lock") private var d = 0
    @GuardedBy("companionLock") private var e = 0
    @GuardedBy("lockMethod()") private var f = 0
    @GuardedBy("privateMethod()") private var g = 0
    @GuardedBy("Guards.this") private var h = 0
    @GuardedBy("Derived.this.lock") private var i = 0
    @GuardedBy("this.lock") private var j = 0
}

class Generic<T : Any>(val t: T, private val ctor: Any, var ctorVar: Any, plain: Any) {
    @GuardedBy("t") private var a = 0
    @GuardedBy("ctor") private var b = 0
    @GuardedBy("ctorVar") private var c = 0
    @GuardedBy("plain") private var d = 0
}

interface Itf {
    val lock: Any
    @get:GuardedBy("lock") val a: Int
    @GuardedBy("lock") fun f()
    @GuardedBy("this") fun g()
    @GuardedBy("getLock()") fun h()
}

abstract class Abs : Itf {
    override val lock = Any()
    @GuardedBy("lock") private var a1 = 0
    abstract val absLock: Any
    @GuardedBy("absLock") private var a2 = 0
}

enum class E {
    A, B;
    private val lock = Any()
    @GuardedBy("lock") private var a = 0
    @GuardedBy("A") private var b = 0
    @GuardedBy("missing") private var c = 0
}

private val topLock = Any()
private var topVarLock = Any()
@GuardedBy("topLock") private var t1 = 0
@GuardedBy("GuardsKt.topLock") private var t2 = 0
@GuardedBy("missing") private var t3 = 0
@GuardedBy("topLock") private fun t4() {}
@GuardedBy("missing") private fun t5() {}
@GuardedBy("this") private var t6 = 0
@GuardedBy("GuardsKt.class") private var t7 = 0
@GuardedBy("topVarLock") private var t8 = 0
@GuardedBy("OtherObject.objectLock") private var t9 = 0
