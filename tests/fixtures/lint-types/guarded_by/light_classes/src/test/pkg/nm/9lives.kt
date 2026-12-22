package test.pkg.nm
import androidx.annotation.GuardedBy
private val lock = Any()
@GuardedBy("lock") private var x = 0
fun f9() { x++ }
