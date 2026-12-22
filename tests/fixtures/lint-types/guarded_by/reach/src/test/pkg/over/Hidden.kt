package test.pkg.over

import androidx.annotation.GuardedBy
import kotlin.contracts.ExperimentalContracts
import kotlin.contracts.contract

class Box {
    var size = 0
    var total = 0
    fun open() {}
    fun top() {}
}
@GuardedBy("HiddenKt.class") var total = 1
@GuardedBy("HiddenKt.class") fun top() {}

@OptIn(ExperimentalContracts::class)
fun Any.isBox(): Boolean {
    contract { returns(true) implies (this@isBox is Box) }
    return this is Box
}

/** What an inner receiver is cast to has the name first. */
class Holder {
    @GuardedBy("this") var size = 0
    @GuardedBy("this") fun open() {}
    fun plain(a: Any) = a.run { size; open(); total; top() }
    fun cast(a: Any) = a.run { if (this is Box) { size; open(); total; top() } }
    fun by(a: Any) = with(a) { if (isBox()) { size; open(); total; top() } }
    fun whenIs(a: Any) = a.apply { when (this) { is Box -> { size; open() } } }
    fun inObject(a: Any) = a.run { if (this is Box) object : Runnable { override fun run() { size; open(); total } } else null }
    fun Any.extension() { if (this !is Box) return; size; open(); total; top() }
    fun own(a: Any) { if (a is Box) { size; open(); a.size; a.open() } }
    override fun equals(other: Any?): Boolean { if (this === other) return true; size; open(); return other is Holder && size == other.size }
}
fun Any.outside() { if (this is Box) { total; top(); size } else { total; top() } }
