package other.pkg

import android.app.Activity
import android.content.Intent
import com.google.android.gms.instantapps.*
import com.google.android.gms.instantapps.InstantApps.*

/** This package's own declarations, which the star imports do not hide. */
object InstantApps {
    fun showInstallPrompt(a: Activity, i: Intent?, c: Int, r: String?) = a.isFinishing && i == null && c == 0 && r == null
}

fun showInstallPrompt(a: Activity, i: Intent?, c: Int, r: String?) = InstantApps.showInstallPrompt(a, i, c, r)

fun shadowed(a: Activity) = showInstallPrompt(a, null, 0, null)
