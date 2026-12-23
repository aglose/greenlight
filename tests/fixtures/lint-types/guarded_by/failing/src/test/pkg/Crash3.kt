package crash

import androidx.annotation.GuardedBy

class Cr3 {
    @GuardedBy("this") private var x = 1
    fun m() { a; b }
    companion object {
        @GuardedBy("this") @GuardedBy("nope") val a = 1
        @get:GuardedBy("this") @get:GuardedBy("nope") val b = 1
        fun n() { a; b }
    }
    fun k() { x }
}
