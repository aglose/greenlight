package test.pkg.durations

import androidx.annotation.GuardedBy
import kotlin.time.Duration
import kotlin.time.Duration.Companion.seconds

@field:GuardedBy("this") internal val D1: Duration = 30.seconds
@GuardedBy("this") internal val D2: Duration = 30.seconds
@GuardedBy("this") val D3: Duration = 30.seconds
@GuardedBy("this") val D4 = 30.seconds
@GuardedBy("this") private val D5: Duration = 30.seconds
@GuardedBy("this") internal val D6: Wrap = Wrap(1)
@GuardedBy("this") val D7: Wrap = Wrap(1)
@GuardedBy("this") val D8: UInt = 1u
@JvmInline value class Wrap(val i: Int)
fun use() { D1; D2; D3; D4; D5; D6; D7; D8 }
fun use2(a: Duration = D1, b: Any = D2, c: Any = D3) {}
@Synchronized fun use3(a: Duration = D1, b: Any = D2, c: Any = D3) { D1; D2; D3 }
class Du {
    @GuardedBy("this") internal val d1: Duration = 30.seconds
    @GuardedBy("this") val d2: Duration = 30.seconds
    @GuardedBy("this") val d3 = 30.seconds
    @GuardedBy("this") private val d4: Duration = 30.seconds
    @GuardedBy("this") var d5: Wrap = Wrap(1)
    fun use(a: Any = d1) { d1; d2; d3; d4; d5 }
    fun use2(a: Duration = d1) { d1; d2; d3; d4; d5; d5 = d5 }
}
