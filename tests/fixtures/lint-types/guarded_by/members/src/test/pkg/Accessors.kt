package test.pkg

import androidx.annotation.GuardedBy

open class Open

// A default accessor of a guarded field is an access of it, where lint finds the accessor.
abstract class Accessors<T>(t: T) {
    val lock = Any()

    @GuardedBy("lock") var list: List<String> = listOf()
    @GuardedBy("lock") var openList: List<Open> = listOf()
    @GuardedBy("lock") val openVal: List<Open> = listOf()
    @GuardedBy("lock") var mutable: MutableList<Open> = mutableListOf()
    @GuardedBy("lock") var map: Map<String, Open> = mapOf()
    @GuardedBy("lock") var anyList: List<Any> = listOf()
    @GuardedBy("lock") var function: (Open) -> Unit = {}
    @GuardedBy("lock") var supplier: () -> Open = { Open() }
    @GuardedBy("lock") var array: Array<Open> = arrayOf()
    @GuardedBy("lock") var outArray: Array<out Open> = arrayOf()
    @GuardedBy("lock") var string: String? = null
    @GuardedBy("lock") var generic: T = t
    @GuardedBy("lock") var boxed: Int? = null
    @GuardedBy("lock") var bool = false
    @GuardedBy("lock") var isBool = false
    @GuardedBy("lock") var issue = false
    @GuardedBy("lock") var unsigned: UInt = 1u
    @GuardedBy("lock") var any: Any = 1
    @GuardedBy("lock") var comparable: Comparable<String> = ""
    @GuardedBy("lock") var star: List<*> = listOf<Int>()
    @GuardedBy("lock") var klass: Class<out Open> = Open::class.java
    @GuardedBy("lock") var iterable: Iterable<Open> = listOf()

    @GuardedBy("lock") var Upper = 0
    @GuardedBy("lock") var _under = 0
    @GuardedBy("lock") var aB = 0
    @GuardedBy("lock") var `with space` = 0

    @GuardedBy("lock") var bodyGet = 0
        get() = field + 1

    @GuardedBy("lock") var bodySet = 0
        set(value) {
            field = value + 1
        }

    @GuardedBy("lock") var noFieldGet: Int
        get() = 1
        set(value) {}

    @GuardedBy("lock") var plainGet = 0
        get

    @GuardedBy("lock") var protectedSet = 0
        protected set

    @GuardedBy("lock") var internalSet = 0
        internal set

    @GuardedBy("lock") var privateSetBody = 0
        private set(value) {
            field = value
        }

    @GuardedBy("lock") @get:Synchronized var syncGet = 0
    @GuardedBy("this") @get:Synchronized var syncGetThis = 0
    @GuardedBy("this") @get:Synchronized @set:Synchronized var syncBoth = 0
    @GuardedBy("lock") @get:GuardedBy("lock") @set:GuardedBy("lock") var allThree = 0
    @GuardedBy("lock") @get:GuardedBy("lock") var getToo = 0
    @GuardedBy("lock") @get:JvmName("renamed") var renamed = 0
    @GuardedBy("lock") @get:GuardedBy("lock") private var privGet = 0
    @GuardedBy("this") @get:Synchronized private var privSync = 0
    @get:GuardedBy("lock") private var privGetOnly = 0
    @GuardedBy("lock") open var opened = 0
    @GuardedBy("lock") @Volatile var volatile = 0
    @GuardedBy("lock") @get:JvmSynthetic var synthetic = 0

    @GuardedBy("lock") private var fieldWrites = 0
        get() {
            field = 1
            field++
            return field
        }

    @GuardedBy("lock") private val isFlag = false
        get() = field

    @GuardedBy("lock") private var privBodySet = 0
        set(value) {
            field = value
        }

    fun uses() {
        privGet = 1
        println(privGet)
        println(privSync)
        println(privGetOnly)
        privBodySet = 1
        println(privBodySet)
        privBodySet++
        protectedSet = 1
        internalSet = 1
        internalSet++
        privateSetBody = 1
        bodyGet = 1
        println(bodyGet)
        println(isFlag)
        println(allThree)
        allThree++
        getToo = 1
        println(getToo)
        println(renamed)
        val a = this::allThree
        val b = ::allThree
        val c = ::privGet
        val d = Accessors<*>::getToo
    }
}

object AnObject {
    private val lock = Any()
    @GuardedBy("lock") private var priv = 0
    @GuardedBy("lock") var pub = 0
    @JvmStatic @GuardedBy("lock") var static = 0
    @GuardedBy("lock") @JvmField var field = 0
    @GuardedBy("lock") private const val CONST = 0
    @GuardedBy("lock") lateinit var late: String

    fun f() {
        priv++
        println(pub)
        println(static)
        println(field)
        println(CONST)
        println(late)
        AnObject.priv++
        synchronized(lock) { AnObject.priv++ }
        synchronized(AnObject.lock) { priv++ }
    }

    @JvmStatic
    fun g() {
        priv++
        synchronized(lock) { priv++ }
    }
}

class WithCompanion {
    companion object {
        private val lock = Any()
        @GuardedBy("lock") private var priv = 0
        @GuardedBy("lock") var pub = 0
        @GuardedBy("lock") @JvmField var field = 0
        @GuardedBy("lock") @JvmStatic var static = 0
        @GuardedBy("lock") private const val CONST = 0
        @GuardedBy("lock") private lateinit var late: String
        @get:GuardedBy("lock") var getter = 0
        @GuardedBy("lock") private var bodyGet = 0
            get() = field

        fun f() {
            priv++
            println(pub)
            println(field)
            println(CONST)
            println(late)
            println(getter)
            println(bodyGet)
        }
    }

    fun g() {
        priv++
        println(field)
        WithCompanion.priv++
        println(WithCompanion.priv)
        println(getter)
        Companion.priv++
        synchronized(lock) { Companion.priv++ }
    }
}

class NamedCompanion {
    companion object Factory {
        private val lock = Any()
        @GuardedBy("lock") private var priv = 0
        @GuardedBy("NamedCompanion.lock") private var priv2 = 0
        @GuardedBy("this") private var priv3 = 0
        fun f() {
            priv++
            priv2++
            synchronized(lock) { priv++; priv2++ }
        }
    }
}

interface WithCompanionInterface {
    companion object {
        private val lock = Any()
        @GuardedBy("lock") private var priv = 0
        @GuardedBy("lock") @JvmField val field = 0
        @GuardedBy("missing") private var priv2 = 0
        @GuardedBy("this") private var priv3 = 0
        fun f() {
            priv++
            priv3++
            println(field)
            synchronized(lock) { priv++ }
        }
    }
}

enum class AnEnum(@GuardedBy("lock") private var ctor: Int) {
    A(1),
    B(2) {
        override fun f() {
            println(pub)
            println(prot)
        }
    };

    private val lock = Any()
    @GuardedBy("lock") private var priv = 0
    @GuardedBy("lock") var pub = 0
    @GuardedBy("lock") @JvmField protected var prot = 0

    open fun f() {
        priv++
        ctor++
        synchronized(lock) { priv++; ctor++ }
    }
}

@GuardedBy("topLock") var topPub = 0
@GuardedBy("topLock") private var topPriv = 0
private val topLock = Any()
@get:GuardedBy("topLock") var topGet = 0

class CtorProps(
    val lock: Any,
    @GuardedBy("lock") private var priv: Int,
    @GuardedBy("lock") var pub: Int,
    @GuardedBy("lock") @JvmField val field: Int,
    @GuardedBy("lock") val withDefault: Int = 1,
    @get:GuardedBy("lock") val getter: Int = 1,
    @set:GuardedBy("lock") var setter: Int = 1,
    @get:GuardedBy("lock") private val privGetter: Int = 1,
    @get:GuardedBy("lock") val isGetter: Boolean = false,
    @get:GuardedBy("lock") val getterList: List<Open> = listOf(),
    @set:GuardedBy("lock") var setterList: List<Open> = listOf(),
) {
    fun f(o: CtorProps) {
        priv++
        pub++
        println(field)
        println(withDefault)
        println(getter)
        o.priv++
        o.pub++
        println(o.pub)
        println(o.field)
        println(o.getter)
        this.priv++
        this.pub++
        println(this.getter)
        synchronized(lock) { priv++; pub++; this.priv++ }
        synchronized(o.lock) { o.priv++; o.pub++ }
        synchronized(this.lock) { priv++; pub++; this.priv++ }
    }

    class Nested {
        fun f(o: CtorProps) {
            o.priv++
            println(o.pub)
            synchronized(o.lock) { o.priv++; println(o.pub) }
        }
    }
}

fun ctorFromOutside(o: CtorProps) {
    println(o.pub)
    o.pub = 1
    println(o.field)
    println(o.getter)
    println(o.setter)
    o.setter = 1
    synchronized(o.lock) { println(o.pub); println(o.field); println(o.getter); o.setter = 1 }
}

data class DataProps(private val lock: Any, @GuardedBy("lock") var a: Int, @GuardedBy("lock") private var b: Int) {
    fun f() = a + b
}

class Overloads @JvmOverloads constructor(
    val lock: Any,
    @GuardedBy("lock") private var a: Int = 0,
    @GuardedBy("missing") private var b: Int = 0,
    @get:GuardedBy("lock") val c: Int = 0,
) {
    @JvmOverloads
    @GuardedBy("missing")
    fun f(x: Int = 0, y: Int = a) {}

    @JvmOverloads
    @GuardedBy("lock")
    fun g(x: Int = a) {
        a++
        g()
    }

    @JvmOverloads
    fun h(x: Int = 0, y: Int = 0) {
        a++
        g()
    }
}
