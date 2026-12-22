package crash

import androidx.annotation.GuardedBy

class Cr2 {
    fun m() { f(); f(); f() }
    fun m2() { synchronized(this) { f() } }
    companion object {
        @JvmStatic @GuardedBy("this") @GuardedBy("this") fun f() = 1
        fun n() { f() }
    }
}
