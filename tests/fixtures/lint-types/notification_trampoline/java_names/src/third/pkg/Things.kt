package third.pkg

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

class Kt : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {}
}

typealias Al = Kt
typealias NotHidden = Kt
typealias IntentAlias = Intent
typealias AliasedInPackage = Kt

object Holder {
    val shared = Intent("x")
    private val mine = Intent("x")
}
