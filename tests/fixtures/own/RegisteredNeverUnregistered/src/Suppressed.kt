package fixture.registered4

import android.net.ConnectivityManager
import androidx.activity.ComponentActivity

@Suppress("RegisteredNeverUnregistered")
class A : ComponentActivity() {
    override fun onStart() { super.onStart(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) }
}

@Suppress("greenlight:RegisteredNeverUnregistered")
class B : ComponentActivity() {
    override fun onStart() { super.onStart(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) }
}

@Suppress("leaks")
class C : ComponentActivity() {
    override fun onStart() { super.onStart(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) }
}

@Suppress("leaks:RegisteredNeverUnregistered")
class D : ComponentActivity() {
    override fun onStart() { super.onStart(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) }
}

// Not suppressed: another tool's prefix.
@Suppress("detekt:RegisteredNeverUnregistered")
class E : ComponentActivity() {
    override fun onStart() { super.onStart(); getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(ConnectivityManager.NetworkCallback()) }
}
