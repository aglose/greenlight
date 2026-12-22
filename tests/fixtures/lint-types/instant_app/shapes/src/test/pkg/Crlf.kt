package test.pkg

import android.app.Activity
import com.google.android.gms.instantapps.InstantApps

fun crlf(a: Activity) {
    println("""
      é
    """); InstantApps.showInstallPrompt(a, null, 0, null)
    InstantApps
        .showInstallPrompt(a, null, 0, null)
}
