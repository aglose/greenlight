@file:JvmName("Multi")
@file:JvmMultifileClass

package test.pkg

import androidx.annotation.GuardedBy

@GuardedBy("multiLock") private var a = 0
@GuardedBy("localMultiLock") private var b = 0
@GuardedBy("Multi.multiLock") private var c = 0
@GuardedBy("Multi.class") private var d = 0
private val localMultiLock = Any()
fun useMulti() { a++; b++; c++; d++; synchronized(multiLock) { a++; c++ }; synchronized(localMultiLock) { b++ } }
@GuardedBy("multiFun()") private var e = 0
