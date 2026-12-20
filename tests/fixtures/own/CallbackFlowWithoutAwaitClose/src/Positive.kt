package own.cbflow

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

interface Listener { fun onValue(v: Int) }
class Source { fun add(l: Listener) {}; fun remove(l: Listener) {} }

// A listener registered, nothing waits.
fun registered(src: Source): Flow<Int> = callbackFlow {
    val l = object : Listener {
        override fun onValue(v: Int) { trySend(v) }
    }
    src.add(l)
}

// Sends and returns.
fun literal(): Flow<Int> = callbackFlow {
    trySend(1)
    send(2)
}

// A launched child does not keep the block from returning.
fun launched(source: Flow<Int>): Flow<Int> = callbackFlow {
    launch { source.collect { send(it) } }
}

// `withContext` returns when its block does.
fun onMain(src: Source): Flow<Int> = callbackFlow {
    val l = object : Listener {
        override fun onValue(v: Int) { trySend(v) }
    }
    withContext(Dispatchers.Default) {
        src.add(l)
    }
}

// `delay` returns; `isActive` is a property.
fun delayed(): Flow<String> = callbackFlow {
    delay(10)
    if (isActive) trySend("x")
}

// Scope functions run in place; `repeat` with a literal count ends.
fun scoped(src: Source): Flow<Int> = callbackFlow {
    src.run { trySend(1) }
    repeat(3) { send(it) }
}

// An early return is a normal return too.
fun early(flag: Boolean): Flow<Int> = callbackFlow {
    if (flag) return@callbackFlow
    trySend(1)
}

// Empty.
fun empty(): Flow<Int> = callbackFlow { }
