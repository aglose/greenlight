@file:JvmMultifileClass
@file:JvmName("Zoned")

package test.pkg

import com.google.android.gms.instantapps.InstantApps

private val top = InstantApps.showInstallPrompt(act, null, 8, null)
val pub = InstantApps.showInstallPrompt(act, null, 9, null)
val g get() = InstantApps.showInstallPrompt(act, null, 10, null)
val l by lazy { InstantApps.showInstallPrompt(act, null, 11, null) }
private fun f(b: Boolean = InstantApps.showInstallPrompt(act, null, 12, null)) = InstantApps.showInstallPrompt(act, null, 12, null)
@JvmField val field = InstantApps.showInstallPrompt(act, null, 13, null)
class InMulti { init { InstantApps.showInstallPrompt(act, null, 14, null) } }
