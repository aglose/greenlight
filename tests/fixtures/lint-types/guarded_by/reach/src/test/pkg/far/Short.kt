package test.pkg.far

import androidx.annotation.GuardedBy

class Short : Far() {
    @GuardedBy("lockOfFar()") private var a = 0
    fun use() = a
}
