package fixture.awaitclose3

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.SharedPreferences
import android.net.ConnectivityManager
import android.net.Network
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

// No unregister name in this file: each case is silent for its own reason.
object Tracker { fun track(cb: Any) {} }
interface Steady { fun onDone() }
class Service { fun waitFor(l: Steady) {} }
class Controller
fun onDestroyed(c: Controller) {}

fun negatives(cm: ConnectivityManager, ctx: Context, prefs: SharedPreferences, svc: Service, shared: ConnectivityManager.NetworkCallback): List<Flow<Any>> = listOf(
    // a project call in finally may unregister out of sight
    callbackFlow { val c = Controller(); val cb = ConnectivityManager.NetworkCallback(); try { cm.registerDefaultNetworkCallback(cb); awaitClose() } finally { withContext(NonCancellable) { onDestroyed(c) } } },
    // no table pair
    callbackFlow { svc.waitFor(object : Steady { override fun onDone() { close() } }); awaitClose {} },
    // weakly held: not in the table
    callbackFlow { val l = SharedPreferences.OnSharedPreferenceChangeListener { _, k -> trySend(k ?: "") }; prefs.registerOnSharedPreferenceChangeListener(l); awaitClose() },
    // nothing registered
    callbackFlow<Any> { trySend(1); awaitClose() },
    // the callback escapes
    callbackFlow { val cb = ConnectivityManager.NetworkCallback(); cm.registerDefaultNetworkCallback(cb); Tracker.track(cb); awaitClose() },
    // a parameter used elsewhere too
    callbackFlow<Any> { cm.registerDefaultNetworkCallback(shared); awaitClose() },
    // null receiver: reads the sticky intent
    callbackFlow<Any> { ctx.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)); awaitClose() },
    // no exported flag: lint's UnspecifiedRegisterReceiverFlag may report this call
    callbackFlow<Any> { ctx.registerReceiver(object : android.content.BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) {} }, IntentFilter("b")); awaitClose() },
    // registered in a launched coroutine: not the block's own execution
    callbackFlow<Any> { launch { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) }; awaitClose() },
    // one awaitClose is not empty
    callbackFlow<Any> { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); if (cm.isDefaultNetworkActive) awaitClose { println() } else awaitClose() },
    // not callbackFlow
    flow<Network> { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) },
)

fun other(shared: ConnectivityManager.NetworkCallback) = Tracker.track(shared)
