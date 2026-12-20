package fixture.registered

import android.app.Application
import android.app.Service
import android.content.BroadcastReceiver
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.database.ContentObserver
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.net.ConnectivityManager
import android.net.Network
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.core.content.ContextCompat
import androidx.fragment.app.Fragment
import androidx.lifecycle.ViewModel

class NetActivity : ComponentActivity() {
    private val cb = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {}
    }

    override fun onStart() {
        super.onStart()
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(cb)
    }
}

class SensorFragment : Fragment(), SensorEventListener {
    override fun onResume() {
        super.onResume()
        val sm = requireContext().getSystemService(SensorManager::class.java)
        sm.registerListener(this, sm.getDefaultSensor(Sensor.TYPE_LIGHT), SensorManager.SENSOR_DELAY_UI)
    }

    override fun onSensorChanged(event: SensorEvent) {}
    override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) {}
}

class AppReceiverActivity : ComponentActivity() {
    private val receiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {}
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ContextCompat.registerReceiver(applicationContext, receiver, IntentFilter(Intent.ACTION_TIME_TICK), ContextCompat.RECEIVER_NOT_EXPORTED)
    }
}

class ObserverService : Service() {
    private val observer = object : ContentObserver(Handler(Looper.getMainLooper())) {}

    override fun onCreate() {
        super.onCreate()
        val resolver: ContentResolver = contentResolver
        resolver.registerContentObserver(Settings.System.CONTENT_URI, true, observer)
    }

    override fun onBind(intent: Intent?): IBinder? = null
}

class TrackingViewModel(app: Application) : ViewModel() {
    private val callbacks = object : Application.ActivityLifecycleCallbacks {
        override fun onActivityCreated(a: android.app.Activity, b: Bundle?) {}
        override fun onActivityStarted(a: android.app.Activity) {}
        override fun onActivityResumed(a: android.app.Activity) {}
        override fun onActivityPaused(a: android.app.Activity) {}
        override fun onActivityStopped(a: android.app.Activity) {}
        override fun onActivitySaveInstanceState(a: android.app.Activity, b: Bundle) {}
        override fun onActivityDestroyed(a: android.app.Activity) {}
    }

    init {
        app.registerActivityLifecycleCallbacks(callbacks)
    }
}

class LocalCallbackActivity : ComponentActivity() {
    override fun onStart() {
        super.onStart()
        val cm = getSystemService(ConnectivityManager::class.java)
        val local = ConnectivityManager.NetworkCallback()
        cm.registerDefaultNetworkCallback(local)
    }
}
