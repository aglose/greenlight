package own.cbflow.suppressed

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow

@Suppress("CallbackFlowWithoutAwaitClose")
fun byId(): Flow<Int> = callbackFlow { trySend(1) }

@Suppress("greenlight:CallbackFlowWithoutAwaitClose")
fun byPrefixedId(): Flow<Int> = callbackFlow { trySend(1) }

@Suppress("leaks")
fun bySet(): Flow<Int> = callbackFlow { trySend(1) }

@Suppress("RegexInLoop")
fun notSuppressed(): Flow<Int> = callbackFlow { trySend(1) }
