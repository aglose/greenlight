package com.example

import androidx.lifecycle.Lifecycle.State
import kotlin.properties.Delegates
import kotlin.time.Duration
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.test.*

// The last assignment of a field to a field decides. Where the second is none, the first is it.
class Uses(val d: Declared, val g: Generic<Duration>, val b: Base, val e: Derived, val s: Synthetic) {
    private var currentState: Any? = null
    private var o: Any? = null
    val duration: Duration = Duration.ZERO
    val inferred = Duration.ZERO
    val lazily: Duration by lazy { Duration.ZERO }
    private val secret: Duration = Duration.ZERO
        get() = field + field
    private val secretly: Duration by lazy { Duration.ZERO }
    val computed: Duration get() = Duration.ZERO
    val synthetic: Int = 1
        @JvmSynthetic get
    var twice: Duration = Duration.ZERO
        private set
    var late: Duration by Delegates.notNull()
    val int: Int = 1

    fun u0() = runTest { currentState = State.STARTED; o = duration }
    fun u1() = runTest { currentState = State.STARTED; o = inferred }
    fun u2() = runTest { currentState = State.STARTED; o = lazily }
    fun u3() = runTest { currentState = State.STARTED; o = secret }
    fun u4() = runTest { currentState = State.STARTED; o = secretly }
    fun u5() = runTest { currentState = State.STARTED; o = computed }
    fun u6() = runTest { currentState = State.STARTED; o = synthetic }
    fun u7() = runTest { currentState = State.STARTED; o = twice }
    fun u8() = runTest { currentState = State.STARTED; o = late }
    fun u9() = runTest { currentState = State.STARTED; o = int }
    fun u10() = runTest { currentState = State.STARTED; o = Duration.ZERO }
    fun u11() = runTest { currentState = State.STARTED; o = Duration.INFINITE }
    fun u12() = runTest { currentState = State.STARTED; o = Duration.ZERO.inWholeDays }
    fun u13() = runTest { currentState = State.STARTED; o = UInt.MAX_VALUE }
    fun u14() = runTest { currentState = State.STARTED; o = Dispatchers.IO }
    fun u15() = runTest { currentState = State.STARTED; o = String.CASE_INSENSITIVE_ORDER }
    fun u16() = runTest { currentState = State.STARTED; o = testScheduler }
    fun u17() = runTest { currentState = State.STARTED; o = d.duration }
    fun u18() = runTest { currentState = State.STARTED; o = d.inferred }
    fun u19() = runTest { currentState = State.STARTED; o = d.aliased }
    fun u20() = runTest { currentState = State.STARTED; o = d.unsigned }
    fun u21() = runTest { currentState = State.STARTED; o = d.result }
    fun u22() = runTest { currentState = State.STARTED; o = d.id }
    fun u23() = runTest { currentState = State.STARTED; o = d.lazily }
    fun u24() = runTest { currentState = State.STARTED; o = d.computed }
    fun u25() = runTest { currentState = State.STARTED; o = d.list }
    fun u26() = runTest { currentState = State.STARTED; o = d.int }
    fun u27() = runTest { currentState = State.STARTED; o = d.named }
    fun u28() = runTest { currentState = State.STARTED; o = d.hidden }
    fun u29() = runTest { currentState = State.STARTED; o = g.value }
    fun u30() = runTest { currentState = State.STARTED; o = b.open }
    fun u31() = runTest { currentState = State.STARTED; o = b.with }
    fun u32() = runTest { currentState = State.STARTED; o = e.open }
    fun u33() = runTest { currentState = State.STARTED; o = e.with }
    fun u34() = runTest { currentState = State.STARTED; o = Single.typed }
    fun u35() = runTest { currentState = State.STARTED; o = Single.int }
    fun u36() = runTest { currentState = State.STARTED; o = WithCompanion.typed }
    fun u37() = runTest { currentState = State.STARTED; o = WithCompanion.lazily }
    fun u38() = runTest { currentState = State.STARTED; o = Id.NONE }
    fun u39() = runTest { currentState = State.STARTED; o = Id.TYPED }
    fun u40() = runTest { currentState = State.STARTED; o = topLevel }
    fun u41() = runTest { currentState = State.STARTED; o = s.target }
    fun u42() = runTest { currentState = State.STARTED; o = s.accessor }
    fun u43() = runTest { currentState = State.STARTED; o = s.other }
    fun set() = runTest { currentState = State.STARTED; twice = duration }
    fun setOther() = runTest { currentState = State.STARTED; twice = o as Duration }
}
