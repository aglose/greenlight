package f

import androidx.annotation.GuardedBy

@JvmInline value class V(val i: Int)
class Fi { 
    @get:GuardedBy("this") val field: MutableList<in Int> = mutableListOf<Any>()
        get() = field
    fun u(o: Fi) { this.field; field; o.field }
}
class Fi2 { 
    @get:GuardedBy("this") val a: MutableList<in Int> = mutableListOf<Any>()
        get() = field
    @get:GuardedBy("this") val b: MutableList<Int> = mutableListOf()
        get() = field
    @get:GuardedBy("this") val c: MutableList<in Int> = mutableListOf<Any>()
    @get:GuardedBy("this") val d: Int = 1
        get() = field
    @get:GuardedBy("this") var e: Int = 1
        get() = field
    @get:GuardedBy("this") var g: Int = 1
        get() = field
        set(v) { field = v }
    @GuardedBy("this") val h: Int = 1
        get() = field
    fun u(o: Fi2) { a; b; c; d; e; g; h; o.a; o.b; o.d; e = 1; g = 1 }
}
class Fi3 { 
    @get:GuardedBy("this") val field: Int = 1
        get() = field
    fun u(o: Fi3) { this.field; field; o.field }
}
class Fi4 { 
    @get:GuardedBy("this") val field: Int = 1
    fun u(o: Fi4) { this.field; field; o.field }
}
class Fi5 { 
    @GuardedBy("this") val field: Int = 1
        get() = field
    fun u(o: Fi5) { this.field; field; o.field }
}
class Fi6 { 
    @GuardedBy("this") private var field: Int = 1
    @GuardedBy("this") var value: Int = 1
    var x: Int = 1
        get() { field; this.field; value; return field }
        set(value) { field = value; this.field = value; this.value = value }
    fun u(o: Fi6) { this.field; field; o.field }
}
class P { 
    @get:JvmName("a1") @GuardedBy("this") var a: Any = 1
        private set
    @get:JvmName("b1") @GuardedBy("this") internal var b: Any = 1
        private set
    @GuardedBy("this") var c: Any = 1
        private set
    @GuardedBy("this") internal var d: Any = 1
        private set
    @GuardedBy("this") var e: V = V(1)
        private set
    @get:JvmSynthetic @GuardedBy("this") var f: Any = 1
        private set
    @GuardedBy("this") var g: Any = 1
        private set(v) { field = v }
    @get:JvmName("h1") @GuardedBy("this") var h: Any = 1
        private set(v) { field = v }
    @GuardedBy("this") lateinit var i: Any
        private set
    @get:JvmName("k1") @field:GuardedBy("this") lateinit var k: Any
        private set
    fun u(o: P) { a; a = 1; b; b = 1; c; c = 1; d; d = 1; e; e = V(1); f; f = 1; g; g = 1; h; h = 1; i; i = 1; k; k = 1; o.a = 1; o.c = 1; o.d = 1; o.e = V(1); o.f = 1; run { a = 1; c = 1; d = 1; e = V(1); f = 1 } }
}
interface I { companion object {
    @GuardedBy("I.class") var a: Any? = null
        private set
    @GuardedBy("I.class") private var b: Any? = null
    @GuardedBy("I.class") private var c: Any? = null
        get() = field
        set(v) { field = v }
    @GuardedBy("I.class") private val d: Int = 1
        get() = field
    @GuardedBy("I.class") private var e: Any? = null
        get() = field
    @get:GuardedBy("I.class") val f = 1
    @get:JvmName("nm2") @get:GuardedBy("I.class") var g: Any get() = Any(); set(q) { }
    @get:GuardedBy("I.class") var h: Any get() = Any(); set(q) { }
    @get:JvmName("nm3") @get:GuardedBy("I.class") var i: Any = 1
    @get:JvmName("nm4") @set:GuardedBy("I.class") var j: Any = 1
    @GuardedBy("I.class") var k: Any? = null
    @GuardedBy("I.class") internal var l: Any? = null
        internal set
    @GuardedBy("I.class") @JvmField val m: Any? = null
    @GuardedBy("I.class") fun n() = 1
    @GuardedBy("I.class") @JvmName("n5") fun o() = 1
    @GuardedBy("I.class") private val p by lazy { 1 }
    @GuardedBy("I.class") private lateinit var q: Any
    @GuardedBy("I.class") lateinit var r: Any
        private set
    fun u() { a; b; c; d; e; f; g; h; i; j; k; l; m; n(); o(); p; q; r; a = 1; b = 1; c = 1; e = 1; j = 1; k = 1; l = 1; q = 1; r = 1 }
  }
  fun v() { a; b; c; d; e; f; g; h; i; j; k; l; m; n(); o(); p; q; r; I.b; I.g; I.f; b = 1 }
}
class Cc { companion object {
    @GuardedBy("Cc.class") var a: Any? = null
        private set
    @GuardedBy("Cc.class") private var c: Any? = null
        get() = field
        set(v) { field = v }
    @get:JvmName("nm2") @get:GuardedBy("Cc.class") var g: Any get() = Any(); set(q) { }
    @get:JvmName("nm6") @GuardedBy("Cc.class") var h: Any = 1
        private set
    fun u() { a; c; g; h; a = 1; c = 1; h = 1 }
  }
  fun v() { a; c; g; h; a = 1; c = 1; h = 1 }
}
enum class En { E1 {
    @GuardedBy("this") var a: V = V(1)
    @GuardedBy("this") val b: V? = null
        get() = field
    @GuardedBy("this") private var c: V = V(1)
        get() = field
        set(v) { field = v }
    @GuardedBy("this") var d: Any = 1
        get() = field
        set(v) { field = v }
    @GuardedBy("nope") fun e(v: V) = 1
    @GuardedBy("nope") fun f() = V(1)
    @GuardedBy("nope") fun g(): V = V(1)
    @GuardedBy("nope") fun h(a: Any) = 1
    @get:GuardedBy("nope") val i: V = V(1)
    @get:GuardedBy("a") val j: V = V(1)
    @get:GuardedBy("a") val k: Any = 1
    @GuardedBy("nope") val l: V = V(1)
    @GuardedBy("nope") private val m: V = V(1)
    @GuardedBy("a") private val n: Any = 1
    @GuardedBy("nope") fun V.o() = 1
    @GuardedBy("this") fun p(v: V) = 1
    @GuardedBy("this") fun q(v: Any) = 1
    @GuardedBy("this") private var r: V = V(1)
    fun u() { a; b; c; d; p(a); q(1); r; synchronized(a) { n } }
    fun w(v: V) { a; d; q(1); r }
    val y: V get() { d; q(1); return a }
  }, E2 }
class An { @GuardedBy("this") var d: Any = 1; val o = object : Any() { @GuardedBy("nope") fun e(v: V) = 1; @GuardedBy("nope") fun h(a: Any) = 1; @get:GuardedBy("nope") val i: V = V(1); @GuardedBy("this") private var c: V = V(1); fun w(v: V) { d; c }; val y: V get() { d; return V(1) } } }
object Rf { @GuardedBy("this") fun f(a: Any?): V = V(1); @GuardedBy("this") inline fun f(s: String, i: Int = 1) = 1u; @GuardedBy("this") fun g(a: Any?): Any = V(1); @GuardedBy("this") fun g(s: String, i: Int = 1) = 1; @GuardedBy("this") fun h(a: Any?): V = V(1); fun h(s: String, i: Int = 1) = 1; @GuardedBy("this") fun i(a: V) = 1; @GuardedBy("this") fun i(s: String) = 1; @GuardedBy("this") fun j(a: Any): V = V(1); @GuardedBy("this") fun k() = V(1); @GuardedBy("this") fun l(v: V) = V(1); @GuardedBy("this") fun m(a: Any?): V = V(1); @GuardedBy("this") fun m(s: String): V = V(1)
    fun u() { this::f; this::g; this::h; this::i; this::j; this::k; this::l; ::m; ::f; val x: (Any?) -> V = ::f; val y: (Any?) -> Any = ::g; val z: (V) -> Any = ::i } }
