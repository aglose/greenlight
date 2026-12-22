package test.pkg.lib

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantLock
import kotlinx.coroutines.CoroutineDispatcher
import kotlin.coroutines.CoroutineContext

class R1 : ReentrantLock() {
    @GuardedBy("sync") private var a = 0
    fun f() { a++ }
}
class R2 : java.io.StringReader("") {
    @GuardedBy("lock") private var a = 0
    @GuardedBy("str") private var b = 0
    fun f() { a++; b++ }
}
class R3 : java.util.concurrent.ThreadPoolExecutor(1, 1, 1L, java.util.concurrent.TimeUnit.SECONDS, java.util.concurrent.LinkedBlockingQueue()) {
    @GuardedBy("mainLock") private var a = 0
    @GuardedBy("getMainLock()") private var b = 0
    @GuardedBy("addWorker()") private var c = 0
    fun f() { a++; b++; c++ }
}
class R4 : android.app.Activity() {
    @GuardedBy("mLock") private var a = 0
    @GuardedBy("mMainThread") private var b = 0
    @GuardedBy("getWindow()") private var c = 0
    @GuardedBy("window") private var d = 0
    @GuardedBy("RESULT_OK") private var e = 0
    fun f() { a++; b++; c++; d++; e++ }
}
class R5 : kotlinx.coroutines.CompletableDeferred<Int> by kotlinx.coroutines.CompletableDeferred() {
    @GuardedBy("lock") private var a = 0
    fun f() { a++ }
}
class R7 : java.util.ArrayList<Int>() {
    @GuardedBy("elementData") private var a = 0
    @GuardedBy("modCount") private var b = 0
    @GuardedBy("grow()") private var c = 0
    fun f() { a++; b++; c++ }
}
class R8(e: Throwable) : kotlinx.coroutines.CompletionHandlerException("", e) {
    @GuardedBy("detailMessage") private var a = 0
    @GuardedBy("cause") private var b = 0
    fun f() { a++; b++ }
}
