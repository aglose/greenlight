// Silent: the callback is handed, through backticked names, to code that undoes the registration.
package fixtures.escaped17
import android.net.ConnectivityManager

import androidx.activity.ComponentActivity
class A: ComponentActivity() {
 private val cb = ConnectivityManager.NetworkCallback()
 override fun onStart(){
  super.onStart()
  val cm = getSystemService(ConnectivityManager::class.java)
  cm.registerDefaultNetworkCallback(cb)
 }
 override fun onStop(){
  `cb`.detach(getSystemService(ConnectivityManager::class.java))
  super.onStop()
 }
}

