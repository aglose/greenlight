package com.google.android.gms.instantapps

import android.app.Activity

object InstantApps {
    @JvmStatic
    fun showInstallPrompt(activity: Activity) = activity.isFinishing

    @JvmStatic
    @Deprecated("gone")
    fun showInstallPrompt(activity: Activity, code: Int) = activity.isFinishing && code == 0

    @JvmStatic
    @java.lang.Deprecated
    fun showInstallPrompt(activity: Activity, code: Int, referrer: String) = activity.isFinishing && code == referrer.length
}
