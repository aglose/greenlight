package own.cbflow.trailing

import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow

// Reported: each block can return with the channel open. A collector that cancels first
// (`take(1)` during the trailing `delay`) does not see the exception; one that waits does.
fun sentThenDelayed(): Flow<Int> = callbackFlow { send(1); delay(1000L) }

fun triedThenDelayed(): Flow<Int> = callbackFlow { trySend(2); delay(1000L) }

fun delayedThenSent(): Flow<Int> = callbackFlow { delay(10L); send(3) }
