package d5s2

import d5.*
@Suppress("DEPRECATION") class C1 : O() { fun x(p: O?) { f() } }
class C2 {
    @Suppress("DEPRECATION") val p: O? = O()
    val q: O? = null
    fun m(@Suppress("DEPRECATION") a: O?, b: O?) {}
    @Suppress("DEPRECATION") fun n(a: O?): O? = null
    fun o() = @Suppress("DEPRECATION") f()
    fun p() { val z = @Suppress("DEPRECATION") O() ; f() }
    fun q2() { @Suppress("DEPRECATION") val z: O? = null; f() }
    fun r() { @Suppress("DEPRECATION") run { f() }; f() }
    fun s() { run @Suppress("DEPRECATION") { f() } }
    @Suppress("DEPRECATION_ERROR") fun t() { f() }
    @Suppress("Deprecation") fun u() { f() }
    @Suppress("deprecation") fun v() { f() }
    @SuppressWarnings("DEPRECATION") fun w() { f() }
    @SuppressWarnings("Deprecation") fun w2() { f() }
    @Suppress("WARNINGS") fun x() { f() }
    @Suppress("detekt.Deprecation") fun y() { f() }
    @Suppress("detekt:Deprecation") fun y2() { f() }
    @Suppress("All") fun z() { f() }
    @Suppress("all") fun z2() { f() }
    @Suppress("detekt.all") fun z3() { f() }
    @Suppress("detekt") fun z4() { f() }
    @Suppress("DEPRECATION") val getter: Int get() = run { f(); 1 }
    fun anon() = object : O() { }
    fun anon2() = object : Cb { override fun run() {} }
    fun call(c: Cb) { c.run() }
    fun call2() { O.mk(); O.Companion.mk() }
    fun enumLike() = listOf<O>()
}
enum class En(val o: O?) { X(null), Y(O()) }
