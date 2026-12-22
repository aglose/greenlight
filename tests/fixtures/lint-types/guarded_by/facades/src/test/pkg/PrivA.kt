package test.pkg

import androidx.annotation.GuardedBy

private val lock = Any()
@GuardedBy("lock") private var state = 0
@GuardedBy("lock") private fun helper() = 1
@GuardedBy("lock") private fun helper2(i: Int) = 1
@GuardedBy("lock") private val String.ext get() = 1
@GuardedBy("lock") private fun String.extf() = 1
@GuardedBy("lock") internal var shared = 0
@GuardedBy("lock") fun pub() = 1
@GuardedBy("lock") fun imported() = 1
private class PC { @GuardedBy("this") fun m() = 1 }
private object PO { @GuardedBy("this") fun m() = 1 }
fun useA() { state; helper(); helper2(1); "".ext; "".extf(); shared; pub(); imported(); PC().m(); PO.m(); synchronized(lock) { state; helper(); helper2(1); "".extf(); shared; pub() } }
