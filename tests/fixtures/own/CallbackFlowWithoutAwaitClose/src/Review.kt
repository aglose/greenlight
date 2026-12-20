package own.cbflow.review

import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel as stop
import kotlinx.coroutines.channels.ProducerScope
import kotlinx.coroutines.channels.awaitClose as wait
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow

val ProducerScope<Int>.finished: Boolean get() = close()

class Repo {
    private val ProducerScope<Int>.done: Boolean get() = close()
    fun memberExtensionProperty(): Flow<Int> = callbackFlow { trySend(1); done }                 // member extension property (31)
}

fun reviewNegatives(job: Job, timeout: Long): List<Flow<Int>> = listOf(
    callbackFlow { trySend(1); `close`() },                         // backticked close (30)
    callbackFlow { trySend(2); finished },                          // extension property closes (31)
    callbackFlow { trySend(2); this.finished },                     // the same, on `this`
    callbackFlow { delay(Long.MAX_VALUE) },                         // waits for cancellation (32)
    callbackFlow { delay(9_223_372_036_854_775_807L) },             // the same, as a literal
    callbackFlow { trySend(1); delay(timeout) },                    // a duration not known to end
    callbackFlow { trySend(1); job.join() },                        // may never return
    callbackFlow { trySend(1); stop() },                            // `cancel` under an alias
    callbackFlow { trySend(1); wait() },                            // `awaitClose` under an alias
    callbackFlow { with(this) { trySend(1) } },                     // producer handed to a scope function
)

// Still reported: only sends, and a literal finite delay.
fun reviewPositives(): List<Flow<Int>> = listOf(
    callbackFlow { trySend(3) },                                    // no callback: the message says "any" (47)
    callbackFlow { delay(1_000L); send(4) },
)
