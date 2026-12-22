package test.pkg

import androidx.annotation.GuardedBy

private val lock = Any()
@GuardedBy("lock") private var a = 0
@GuardedBy("Odd_nameKt.class") private var b = 0
@GuardedBy("lock") var c = 0
@GuardedBy("lock") fun d() {}

fun use() {
    a++
    b++
    d()
    synchronized(lock) { a++; b++; d() }
}
