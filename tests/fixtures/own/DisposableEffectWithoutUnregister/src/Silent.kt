package fixture.effectleak3

import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.SharedPreferences
import android.net.ConnectivityManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry

// No undo name in this file: each case is silent for its own reason.
class Insertions { fun applied(x: Int) {} }
class Holder { var cb: Any? = null }
class Owned : LifecycleOwner { override val lifecycle = LifecycleRegistry(this) }

@Composable
fun Negatives(owner: LifecycleOwner, ins: Insertions, cm: ConnectivityManager, ctx: Context, prefs: SharedPreferences, holder: Holder, c: Boolean, shared: ConnectivityManager.NetworkCallback) {
    // no registration
    DisposableEffect(1) { ins.applied(1); onDispose {} }
    // one onDispose is not empty
    DisposableEffect(c) {
        owner.lifecycle.addObserver(LifecycleEventObserver { _, _ -> })
        if (c) onDispose { ins.applied(2) } else onDispose {}
    }
    // receiver owned by this composition
    val mine = remember { Owned() }
    DisposableEffect(mine) { mine.lifecycle.addObserver(LifecycleEventObserver { _, _ -> }); onDispose {} }
    // receiver created inside the effect
    DisposableEffect(Unit) { val lr = LifecycleRegistry(owner); lr.addObserver(LifecycleEventObserver { _, _ -> }); onDispose {} }
    // weakly held: not in the table
    DisposableEffect(prefs) { prefs.registerOnSharedPreferenceChangeListener { _, _ -> }; onDispose {} }
    // null receiver: reads the sticky intent
    DisposableEffect(ctx) { ctx.registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)); onDispose {} }
    // no exported flag: lint's UnspecifiedRegisterReceiverFlag may report this call
    DisposableEffect(ctx) { ctx.registerReceiver(object : android.content.BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) {} }, IntentFilter("b")); onDispose {} }
    // the callback escapes to a holder
    DisposableEffect(cm) { val cb = ConnectivityManager.NetworkCallback(); cm.registerDefaultNetworkCallback(cb); holder.cb = cb; onDispose {} }
    // a parameter: its owner may unregister it elsewhere
    DisposableEffect(cm) { cm.registerDefaultNetworkCallback(shared); onDispose {} }
    // onDispose not empty
    DisposableEffect(cm) { val cb = ConnectivityManager.NetworkCallback(); cm.registerDefaultNetworkCallback(cb); onDispose { ins.applied(3) } }
    // registered in a listener, not by the effect
    DisposableEffect(cm) { val run = Runnable { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) }; run.run(); onDispose {} }
    // LaunchedEffect: out of scope
    LaunchedEffect(cm) { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) }
}
