package test.pkg.nest

import androidx.annotation.GuardedBy

interface F { @get:GuardedBy("this") val it2: F; val tag: Int }
abstract class H : F { override val tag: Int get() = 0 }
open class A { @GuardedBy("this") private var it2: F? = null }
fun <T> mk(): T = TODO()
open class B : A() {
    fun a(pb: B) {
        pb.let { size -> object : H() { override val it2: F = mk(); fun q() { tag; it2 } } }
    }
    fun b(pb: B) {
        pb.let { size -> object : H() { fun q() { tag; it2 } } }
    }
    fun c() { object : H() { fun q() { it2 } } }
    @Synchronized fun d() { object : H() { fun q() { it2 } } }
    @Synchronized fun H.e() { object : H() { fun q() { it2 } } }
    @Synchronized fun H.f() { object : H() { fun q() { val state = name() }; fun name() { object : H() { fun q() { it2 } } } } }
    @Synchronized fun H.g(pb: B) { object : H() { fun name() { pb.let { size -> object : H() { val size: H = mk(); fun q() { it2 } } } } } }
    fun H.h(pb: B) { object : H() { fun name() { pb.let { size -> object : H() { fun q() { it2 } } } } } }
    fun i(pb: B) { object : H() { fun name() { pb.let { object : H() { fun q() { it2 } } } } } }
    fun j(pb: B) { object : H() { fun name() { object : H() { fun q() { it2 } } } } }
    fun k(pb: B) { object : H() { fun name() { it2; pb.let { it2 } } } }
    fun l() = object : H() { override val it2: F get() = mk(); fun q() { it2; super.tag } }
}
