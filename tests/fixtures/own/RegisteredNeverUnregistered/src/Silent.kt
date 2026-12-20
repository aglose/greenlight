package fixture.registered3

import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.SharedPreferences
import android.net.ConnectivityManager
import android.net.Network
import android.os.Bundle
import android.view.View
import android.view.ViewTreeObserver
import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow

// No undo name in this file: each case is silent for its own reason.
object Registry { fun track(cb: Any) {} }

// app singleton by declaration: object
object NetworkWatcher {
    private val cb = object : ConnectivityManager.NetworkCallback() {}
    fun start(cm: ConnectivityManager) = cm.registerDefaultNetworkCallback(cb)
}

// not a finite-lifetime component
class LocaleObserver(private val ctx: Context) {
    init {
        ctx.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) {} }, IntentFilter(Intent.ACTION_LOCALE_CHANGED), Context.RECEIVER_EXPORTED)
    }
}

// flow scope: AwaitCloseWithoutCleanup's
class FlowActivity : ComponentActivity() {
    fun changes(cm: ConnectivityManager): Flow<Network> = callbackFlow {
        val cb = object : ConnectivityManager.NetworkCallback() { override fun onAvailable(n: Network) { trySend(n) } }
        cm.registerDefaultNetworkCallback(cb)
        awaitClose { }
    }
}

// effect scope: DisposableEffectWithoutUnregister's
class EffectActivity : ComponentActivity() {
    @Composable
    fun Effect(cm: ConnectivityManager) {
        DisposableEffect(cm) { cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()); onDispose {} }
    }
}

// composable code
class ComposeActivity : ComponentActivity() {
    @Composable
    fun Screen(cm: ConnectivityManager) {
        cm.registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback())
    }
}

// null receiver: sticky read
class Battery : ComponentActivity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); registerReceiver(null, IntentFilter(Intent.ACTION_BATTERY_CHANGED)) }
}

// no exported flag: lint's UnspecifiedRegisterReceiverFlag may report this call
class NoFlag : ComponentActivity() {
    private val r = object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) {} }
    override fun onStart() { super.onStart(); registerReceiver(r, IntentFilter("w")) }
}

// open: a subclass may unregister
open class BaseActivity : Activity() {
    private val r = object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) {} }
    override fun onStart() { super.onStart(); registerReceiver(r, IntentFilter("z"), Context.RECEIVER_EXPORTED) }
}

// a project supertype: its code may unregister
class Derived : BaseActivity() {
    private val cb = ConnectivityManager.NetworkCallback()
    override fun onResume() { super.onResume(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb) }
}

// callback from the constructor: owned elsewhere
class Injected(private val cb: ConnectivityManager.NetworkCallback) : ComponentActivity() {
    override fun onStart() { super.onStart(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb) }
}

// a property that is not private
class Public : ComponentActivity() {
    val cb = ConnectivityManager.NetworkCallback()
    override fun onStart() { super.onStart(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb) }
}

// callback escapes to a helper
class Escapes : ComponentActivity() {
    private val cb = object : ConnectivityManager.NetworkCallback() {}
    override fun onStart() { super.onStart(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb); Registry.track(cb) }
}

// `this` escapes
class ThisEscapes : ComponentActivity(), android.hardware.SensorEventListener {
    override fun onStart() {
        super.onStart()
        val sm = getSystemService(android.hardware.SensorManager::class.java)
        sm.registerListener(this, sm.getDefaultSensor(android.hardware.Sensor.TYPE_LIGHT), android.hardware.SensorManager.SENSOR_DELAY_UI)
        Registry.track(this)
    }
    override fun onSensorChanged(event: android.hardware.SensorEvent) {}
    override fun onAccuracyChanged(sensor: android.hardware.Sensor, accuracy: Int) {}
}

// weakly held: not in the table
class Prefs : ComponentActivity(), SharedPreferences.OnSharedPreferenceChangeListener {
    override fun onCreate(b: Bundle?) { super.onCreate(b); getPreferences(0).registerOnSharedPreferenceChangeListener(this) }
    override fun onSharedPreferenceChanged(p: SharedPreferences?, k: String?) {}
}

// Activity.registerActivityLifecycleCallbacks: dies with the Activity
class SelfCallbacks : Activity() {
    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        registerActivityLifecycleCallbacks(object : android.app.Application.ActivityLifecycleCallbacks {
            override fun onActivityCreated(a: Activity, b: Bundle?) {}
            override fun onActivityStarted(a: Activity) {}
            override fun onActivityResumed(a: Activity) {}
            override fun onActivityPaused(a: Activity) {}
            override fun onActivityStopped(a: Activity) {}
            override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
            override fun onActivityDestroyed(a: Activity) {}
        })
    }
}

// view-lifetime: not in the table
class MyView(ctx: Context) : View(ctx) {
    init { viewTreeObserver.addOnGlobalLayoutListener(ViewTreeObserver.OnGlobalLayoutListener { }) }
}

// LiveData and Lifecycle observers are not checked in a class
class LifecycleActivity : ComponentActivity() {
    override fun onCreate(b: Bundle?) { super.onCreate(b); lifecycle.addObserver(androidx.lifecycle.LifecycleEventObserver { _, _ -> }) }
}

// Not known: the resolver does not follow `contentResolver.registerContentObserver(…)` straight
// off the synthetic property (the same call through a typed local is reported, Positive.kt).
class ResolverService : android.app.Service() {
    private val observer = object : android.database.ContentObserver(android.os.Handler(android.os.Looper.getMainLooper())) {}
    override fun onCreate() {
        super.onCreate()
        contentResolver.registerContentObserver(android.provider.Settings.System.CONTENT_URI, true, observer)
    }
    override fun onBind(intent: Intent?): android.os.IBinder? = null
}
