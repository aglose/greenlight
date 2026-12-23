package a

import kotlinx.coroutines.*
import kotlinx.coroutines.Dispatchers
import org.junit.Test

class T {
    @Test
    fun a() = runBlocking { delay(100) }

    @Test
    fun b() { runBlocking { work() } }

    @Test
    fun c() = runBlocking<Unit> { launch { delay(1) } }

    @Test
    fun d() = runTest { delay(1) }

    fun e() = runBlocking(Dispatchers.IO) { other.delay(1) }

    suspend fun f() = withContext(Dispatchers.IO) { kotlinx.coroutines.Dispatchers.IO; Dispatchers.Main; IO }
}
