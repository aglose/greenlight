import androidx.annotation.GuardedBy

class NoP {
    @GuardedBy("NoP.one()") private val a = 1
    @GuardedBy("NoP.two()") private val b = 1
    @GuardedBy("NoP.two()") fun f() {}
    @GuardedBy("NoP.lk") private val c = 1
    fun u() { a; b; f(); c }
    companion object { @JvmStatic fun one() = Any(); fun two() = Any(); val lk = Any() }
}
