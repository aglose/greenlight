package crash

import androidx.annotation.GuardedBy

class Cr {
    fun m() { f(); a; g("") }
    companion object {
        @JvmStatic @GuardedBy("this") private fun f() = 1
        @JvmStatic @GuardedBy("this") val a = 1
        @JvmStatic @GuardedBy("this") fun g(s: String, i: Int = 1) = 1
        fun n() { f(); a; g("") }
    }
}
