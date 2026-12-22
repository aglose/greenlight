package test.pkg

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import com.google.android.gms.instantapps.InstantApps
import com.google.android.gms.instantapps.InstantApps as Aliased
import com.google.android.gms.instantapps.InstantApps.showInstallPrompt
import com.google.android.gms.instantapps.InstantApps.showInstallPrompt as prompt

class Prompt(private val activity: Activity) {
    private val shown = InstantApps.showInstallPrompt(activity, null, 0, null)

    init {
        InstantApps.showInstallPrompt(activity, Intent(), 1, "referrer")
    }

    fun imported() {
        showInstallPrompt(activity, null, 0, null)
    }

    fun aliasedClass() {
        Aliased.showInstallPrompt(activity, null, 0, null)
    }

    fun aliasedFunction() {
        prompt(activity, null, 0, null)
    }

    fun qualified() {
        com.google.android.gms.instantapps.InstantApps
            .showInstallPrompt(activity, null, 0, null)
    }

    fun nested() {
        val first = (InstantApps.showInstallPrompt(activity, null, 0, null))
        if (first && !InstantApps.showInstallPrompt(activity, null, 0, null)) return
        InstantApps.showInstallPrompt(activity, null, 0, null).also { println(it) }
        listOf(activity).forEach { InstantApps.showInstallPrompt(it, null, 0, null) }
        println("${InstantApps.showInstallPrompt(activity, null, 0, null)}")
    }

    fun default(shown: Boolean = InstantApps.showInstallPrompt(activity, null, 0, null)) = shown

    fun nullable(host: Activity?) {
        host?.let { InstantApps.showInstallPrompt(it, null, 0, null) }
        InstantApps.showInstallPrompt(host!!, null, 0, null)
    }

    @SuppressLint("InstantAppCall")
    fun suppressed() {
        InstantApps.showInstallPrompt(activity, null, 0, null)
    }

    fun commented() {
        //noinspection InstantAppCall
        InstantApps.showInstallPrompt(activity, null, 0, null)
    }

    /** The nearest calls that are not one. */
    fun others(own: Own) {
        val reference = InstantApps::showInstallPrompt
        println(reference)
        InstantApps.getPackageManagerCompat(activity).isInstantApp
        own.showInstallPrompt(activity, null, 0, null)
        Own.showInstallPrompt(activity)
    }

    class Own {
        fun showInstallPrompt(a: Activity, i: Intent?, code: Int, referrer: String?) = a.isFinishing && i == null && code == 0 && referrer == null

        companion object {
            fun showInstallPrompt(a: Activity) = a.isFinishing
        }
    }
}

fun Activity.showInstallPrompt() = isFinishing

fun extension(activity: Activity) {
    activity.showInstallPrompt()
}
