package own.cbflow

import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.ProducerScope
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.channelFlow
import kotlinx.coroutines.suspendCancellableCoroutine

interface Done { fun done() }
class Registry { fun add(l: Done) {}; fun remove(l: Done) {} }
suspend fun ProducerScope<Int>.registerAndAwait() { awaitClose() }
fun ProducerScope<Int>.finish() { close() }
fun <T> T.finishAny() {}
fun helper(p: ProducerScope<Int>) { p.close() }
fun keep(c: Any) {}
fun <T> forEachInline(xs: List<T>, f: (T) -> Unit) { xs.forEach(f) }
inline fun twice(f: () -> Unit) { f(); f() }

annotation class Test

fun negatives(src: Registry, upstream: Flow<Int>, block: suspend () -> Unit): List<Flow<Int>> = listOf(
    callbackFlow { val l = object : Done { override fun done() {} }; src.add(l); awaitClose { src.remove(l) } }, // awaitClose
    callbackFlow { trySend(1); close() },                                   // closes
    callbackFlow { trySend(1); channel.close() },                           // closes via channel
    callbackFlow { try { awaitCancellation() } finally { } },               // suspends until cancelled
    callbackFlow { upstream.collect { send(it) } },                         // collect may never return
    callbackFlow { registerAndAwait() },                                    // producer helper (suspend)
    callbackFlow { finish() },                                              // producer helper (closes)
    callbackFlow { finishAny() },                                           // generic project extension
    callbackFlow { helper(this) },                                          // producer handed off
    callbackFlow { keep(channel) },                                         // channel handed off
    callbackFlow { val me = this; trySend(1); keep(me) },                   // stored
    callbackFlow { this.also { keep(it) } },                                // through a scope function
    channelFlow { send(1) },                                                // not callbackFlow
    callbackFlow { error("unsupported") },                                  // throws
    callbackFlow { if (upstream.hashCode() > 0) throw IllegalStateException() else TODO() }, // never returns
    callbackFlow { src.add(object : Done { override fun done() { close() } }) }, // close named in the block
    callbackFlow { while (true) { send(1); delay(1000) } },                 // loop
    callbackFlow { coroutineScope { send(1) } },                            // another suspend call
    callbackFlow { block() },                                               // a function value
    callbackFlow { twice { trySend(1) } },                                  // another inline function's lambda
    callbackFlow { repeat(upstream.hashCode()) { send(it) } },              // repeat with a computed count
    callbackFlow { notDeclared(); trySend(1) },                             // unresolved
    callbackFlow { suspendCancellableCoroutine<Unit> { } },                 // waits
    callbackFlow { forEachInline(listOf(1)) { trySend(it) }; awaitClose() }, // awaitClose
)

@Test
fun crashTest(): Flow<Int> = callbackFlow { trySend(1) }                    // deliberate, in a test
