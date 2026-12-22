package test.pkg

import androidx.annotation.GuardedBy

open class Names {
    val lock = Any()
    @GuardedBy("lock") var été = 0
    @GuardedBy("lock") var Été = 0
    @GuardedBy("lock") var URL = ""
    @GuardedBy("lock") var aB = 0
    @GuardedBy("lock") var a = 0
    @GuardedBy("lock") var A1 = 0
    @GuardedBy("lock") var isOpen = false
    @GuardedBy("lock") var is1 = false
    @GuardedBy("lock") var isolated = false
    @GuardedBy("lock") var `is` = false
    @GuardedBy("lock") var _x = 0
    @GuardedBy("lock") var `$y` = 0
    @GuardedBy("lock") var `odd name` = 0
    @GuardedBy("lock") var `1` = 0
    @GuardedBy("lock") var 日本 = 0
    @GuardedBy("lock") var ß = 0
    @GuardedBy("lock") var ǆ = 0
    @GuardedBy("lock") var getX = 0
    @GuardedBy("lock") var get = 0
    @GuardedBy("lock") var set = 0
    @GuardedBy("lock") internal var in1 = 0
    @GuardedBy("lock") protected var pr1 = 0
    @GuardedBy("lock") open var op1 = 0
    fun use() {
        été++; Été++; URL = ""; aB++; a++; A1++; isOpen = !isOpen; is1 = is1; isolated = true; `is` = `is`; _x++; `$y`++; `odd name`++; `1`++; 日本++; ß++; ǆ++; getX++; get++; set++; in1++; pr1++; op1++
    }
}
class NamesP(val lock: Any, @get:GuardedBy("lock") val été: Int, @get:GuardedBy("lock") val Eta: Int, @get:GuardedBy("lock") val isX: Int, @set:GuardedBy("lock") var isY: Int, @get:GuardedBy("lock") val _z: Int, @get:GuardedBy("lock") val ß: Int, @get:GuardedBy("lock") val b: List<Int>, @set:GuardedBy("lock") var c: List<CharSequence>, @GuardedBy("lock") val d: Int, @field:GuardedBy("lock") @get:GuardedBy("lock") internal val e: Int, @set:GuardedBy("lock") internal var f: Int, @param:GuardedBy("lock") val g: Int, @set:GuardedBy("lock") private var h: Int, @setparam:GuardedBy("lock") var i: Int, @property:GuardedBy("lock") var j: Int) {
    fun use() { println(été); println(Eta); println(isX); isY = 1; println(_z); println(ß); println(b); c = listOf(); println(d); println(e); f = 2; println(g); h = 2; i = 2; j = 3 }
}
class Clash {
    private val lock = Any()
    fun getLock() = lock
    @GuardedBy("getLock()") private var a = 0
    @GuardedBy("lock") private var b = 0
    fun getB() = b
    fun setB(x: Int) { b = x }
    @GuardedBy("getB()") private var c = 0
    @GuardedBy("lock") var isD = false
    @GuardedBy("lock") var d = false
    @GuardedBy("lock") var e = false
    fun getE(x: Int) = e
    fun use() { a++; b++; c++; isD = d; d = isD; synchronized(getLock()) { a++; b++ }; synchronized(lock) { a++; b++ } }
}
open class Base1 { open val lock: Any = Any(); protected open val lock2: Any get() = this; protected val lock3 = Any(); private val lock4 = Any() }
abstract class Abs1 : Base1() {
    override val lock: Any = Any()
    abstract val lock5: Any
    @GuardedBy("lock") private var a = 0
    @GuardedBy("lock2") private var b = 0
    @GuardedBy("lock3") private var c = 0
    @GuardedBy("lock4") private var d = 0
    @GuardedBy("lock5") private var e = 0
    @GuardedBy("getLock()") private var f = 0
    @GuardedBy("getLock2()") private var g = 0
    @GuardedBy("getLock5()") private var h = 0
    fun use() { a++; b++; c++; d++; e++; f++; g++; h++; synchronized(lock) { a++; f++ }; synchronized(super.lock) { a++; f++ }; synchronized(lock2) { b++; g++ }; synchronized(lock3) { c++; d++ }; synchronized(lock5) { h++; e++ } }
}
interface HasLock { val lock: Any; val other: Any get() = lock; companion object { val k = Any(); @JvmField val kf = Any(); const val C = "" } }
class Impl(override val lock: Any) : HasLock {
    @GuardedBy("lock") private var a = 0
    @GuardedBy("other") private var b = 0
    @GuardedBy("getOther()") private var c = 0
    @GuardedBy("k") private var d = 0
    @GuardedBy("kf") private var e = 0
    @GuardedBy("C") private var f = 0
    @GuardedBy("HasLock.kf") private var g = 0
    @GuardedBy("HasLock.k") private var h = 0
    @GuardedBy("Companion") private var i = 0
    fun use() { a++; b++; c++; d++; e++; f++; g++; h++; i++; synchronized(HasLock.k) { d++; h++ }; synchronized(HasLock.kf) { e++; g++ }; synchronized(HasLock) { i++ } }
}
class NoProp(lock: Any) { @GuardedBy("lock") private var a = 0; init { a = lock.hashCode() }; fun f() { a++ } }
