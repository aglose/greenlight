package test.pkg

import android.app.Activity
import com.google.android.gms.instantapps.InstantApps

fun show(activity: Activity) {
    InstantApps.showInstallPrompt(activity, null, 0, null)
}
