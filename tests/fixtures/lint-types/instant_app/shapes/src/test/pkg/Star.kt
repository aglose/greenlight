package test.pkg

import android.app.Activity
import android.content.Intent
import com.google.android.gms.instantapps.*
import com.google.android.gms.instantapps.InstantApps.*

fun star(a: Activity) {
    InstantApps.showInstallPrompt(a, null, 0, null)
    showInstallPrompt(a, null, 0, null)
}

class Member {
    fun showInstallPrompt(a: Activity, i: Intent?, c: Int, r: String?) = a.isFinishing && i == null && c == 0 && r == null
    fun show(a: Activity) = showInstallPrompt(a, null, 0, null)
}

fun implicitReceiver(m: Member, a: Activity) = with(m) { showInstallPrompt(a, null, 0, null) }

fun functionTyped(showInstallPrompt: (Activity, Intent?, Int, String?) -> Boolean, a: Activity) = showInstallPrompt(a, null, 0, null)

fun localFunction(a: Activity) {
    fun showInstallPrompt(a: Activity, i: Intent?, c: Int, r: String?) = a.isFinishing && i == null && c == 0 && r == null
    showInstallPrompt(a, null, 0, null)
}
