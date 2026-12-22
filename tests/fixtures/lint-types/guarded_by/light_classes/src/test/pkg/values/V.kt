package test.pkg.values

import androidx.annotation.GuardedBy
import kotlin.time.Duration

@JvmInline value class Id(val v: String) {
    @GuardedBy("missing") fun inside() {}
    @GuardedBy("missing") fun inside2(i: Id) {}
    @get:GuardedBy("missing") val c get() = 1
    fun use() { inside(); inside2(this); c }
    companion object {
        private val lock = Any()
        @GuardedBy("lock") private var n = 0
        fun next() { n++ }
    }
}
@JvmInline value class Num(val v: Int)
@JvmInline value class Gen<T>(val v: T)

interface Itf {
    @GuardedBy("missing") fun a(i: Id)
    @GuardedBy("missing") fun b(): Id
    @GuardedBy("missing") fun c(): Id? = null
    @get:GuardedBy("missing") val d: Id
}
open class V {
    @GuardedBy("missing") fun a(i: Id) {}
    @GuardedBy("missing") fun a2(i: Id?) {}
    @GuardedBy("missing") fun a3(i: List<Id>) {}
    @GuardedBy("missing") fun a4(i: Num) {}
    @GuardedBy("missing") fun a5(i: Gen<String>) {}
    @GuardedBy("missing") fun a6(i: UInt) {}
    @GuardedBy("missing") fun a7(i: Duration = Duration.ZERO) {}
    @GuardedBy("missing") fun a8(i: Result<Int>) {}
    @GuardedBy("missing") fun a9(vararg i: Id) {}
    @GuardedBy("missing") fun a10(i: (Id) -> Unit) {}
    @GuardedBy("missing") fun b(): Id = Id("")
    @GuardedBy("missing") fun b2(): Id? = Id("")
    @GuardedBy("missing") fun b3(): List<Id> = listOf()
    @GuardedBy("missing") fun b4(): UInt = 1u
    @GuardedBy("missing") fun b5(): Result<Int> = Result.success(1)
    @GuardedBy("missing") fun b6() = Duration.ZERO
    @GuardedBy("missing") private fun c(i: Id) {}
    @GuardedBy("missing") internal fun c2(i: Id) {}
    @GuardedBy("missing") protected fun c3(i: Id) {}
    @GuardedBy("missing") open fun c4(i: Id) {}
    @GuardedBy("missing") suspend fun c5(i: Id) {}
    @GuardedBy("missing") @JvmName("x") fun c6(i: Id) {}
    @GuardedBy("missing") @JvmOverloads fun c7(i: Id, j: Int = 1, k: Int = 2) {}
    @GuardedBy("missing") inline fun c8(i: Id, f: () -> Unit) {}
    @GuardedBy("missing") fun <T> c9(i: Id, t: T) {}
    @GuardedBy("missing") infix fun c10(i: Id) {}
    @GuardedBy("missing") operator fun plus(i: Id) = this
    @GuardedBy("missing") fun Id.d() {}
    @GuardedBy("missing") fun Id?.d2() {}
    @GuardedBy("missing") fun over(i: Id) {}
    @GuardedBy("missing") fun over(i: Int) {}
    @GuardedBy("missing") fun over2(i: Id) {}
    @GuardedBy("missing") fun over2(i: String) {}
    companion object {
        @GuardedBy("missing") fun e(i: Id) {}
        @GuardedBy("missing") @JvmStatic fun e2(i: Id) {}
        @GuardedBy("this") fun e3(i: Id) {}
        @GuardedBy("this") @JvmStatic fun e4(i: Id) {}
    }
}
object Obj {
    @GuardedBy("missing") fun e(i: Id) {}
    @GuardedBy("missing") @JvmStatic fun e2(i: Id) {}
}
@GuardedBy("missing") fun top(i: Id) {}
@GuardedBy("missing") fun top2() = Id("")
@GuardedBy("missing") private fun top3(i: Id) {}
@GuardedBy("missing") fun Id.top4() {}
class W<T : V>(val id: Id) {
    private val lock = Any()
    @GuardedBy("mk()") private var a = 0
    @GuardedBy("mk2()") private var b = 0
    @GuardedBy("W.mk()") private var c = 0
    fun mk() = Id("")
    fun mk2(i: Id) = Any()
    @GuardedBy("ovr()") private var d = 0
    fun ovr() = Any()
    fun ovr(i: Id) = Any()
    @GuardedBy("getId()") private var e = 0
    @GuardedBy("getV()") private var f = 0
    val v: Id get() = Id("")
    var vv: Id = Id("")
    @GuardedBy("getVv()") private var g = 0
    @GuardedBy("setVv()") private var h = 0
    @GuardedBy("getNu()") private var i = 0
    val nu: Id? = null
    @GuardedBy("getU()") private var j = 0
    val u = 1u
    @GuardedBy("getL()") private var k = 0
    val l = listOf(1u)
    @GuardedBy("u") private var m = 0
    @GuardedBy("vv") private var n = 0
    fun use() { a++; b++; c++; d++; e++; f++; g++; h++; i++; j++; k++; m++; n++ }
    fun use2(i: Id) { synchronized(mk()) { a++; c++ }; synchronized(mk2(i)) { b++ }; synchronized(this.mk()) { a++ }; synchronized(u) { m++ }; synchronized(vv) { n++; g++ } }
}
