@file:JvmName("TopNamed")
package test.pkg.top

import androidx.annotation.GuardedBy

@JvmInline value class Wrap(val i: Int)
@GuardedBy("this") val a1: Wrap = Wrap(1)
@GuardedBy("this") var a2: Wrap = Wrap(1)
@GuardedBy("this") internal var a3: Wrap = Wrap(1)
@GuardedBy("this") var a4: Wrap? = Wrap(1)
@GuardedBy("this") private var a5: Wrap = Wrap(1)
@GuardedBy("this") lateinit var a6: String
@JvmField @GuardedBy("this") val a7: Int = 1
@GuardedBy("this") const val a8: Int = 1
@GuardedBy("this") private var a9: Wrap = Wrap(1)
    get() = field
@get:GuardedBy("this") val b1: Wrap = Wrap(1)
@GuardedBy("this") fun b2(a: Wrap) {}
@GuardedBy("this") fun b3(): Wrap = Wrap(1)
@GuardedBy("this") val b4: Wrap = Wrap(1)
    get() = field
@GuardedBy("this") var b5: Int = 1
    private set
@GuardedBy("this") var b6: Wrap = Wrap(1)
    private set
fun use() { a1; a2; a2 = a2; a3; a3 = a3; a4; a5; a5 = a5; a6; a7; a8; a9; b1; b2(Wrap(1)); b3(); b4; b5 = 1; b6 = b6; a6 = "" }
object Ob {
    @GuardedBy("this") val a1: Wrap = Wrap(1)
    @GuardedBy("this") var a2: Wrap = Wrap(1)
    @GuardedBy("this") private var a5: Wrap = Wrap(1)
    @GuardedBy("this") lateinit var a6: String
    @GuardedBy("this") var b6: Wrap = Wrap(1)
        private set
    fun use() { a1; a2; a2 = a2; a5; a6; a6 = ""; b6 = b6 }
}
class Co {
    fun use() { a1; a2; a2 = a2; a5; a6; a6 = ""; b6 = b6; Ob.a1; Ob.a2 }
    companion object {
        @GuardedBy("Companion") val a1: Wrap = Wrap(1)
        @GuardedBy("Companion") var a2: Wrap = Wrap(1)
        @GuardedBy("Companion") private var a5: Wrap = Wrap(1)
        @GuardedBy("Companion") lateinit var a6: String
        @GuardedBy("Companion") var b6: Wrap = Wrap(1)
            private set
        fun use2() { a1; a2; a2 = a2; a5; a6; a6 = ""; b6 = b6 }
    }
}
interface Itf { companion object { @GuardedBy("this") val a1: Wrap = Wrap(1); fun u() { a1 } } }
