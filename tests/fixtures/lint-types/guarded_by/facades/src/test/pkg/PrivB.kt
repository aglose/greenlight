package test.pkg

import androidx.annotation.GuardedBy
import other.imported
import other.Thing
import other.*

private val lock = Any()
private var state = 0
private fun helper() = 1
@GuardedBy("this") private fun helper2(i: Int) = 1
private val String.ext get() = 1
private fun String.extf() = 1
private object PO { fun m() = 1 }
fun useB() { state; helper(); helper2(1); "".ext; "".extf(); shared; pub(); imported(); PO.m(); star(); starVal; synchronized(lock) { state; helper(); shared; pub() } }
fun useT(t: Thing) { t.h(); t.m(); with(t) { h(); m(); pub(); shared; imported() } }
