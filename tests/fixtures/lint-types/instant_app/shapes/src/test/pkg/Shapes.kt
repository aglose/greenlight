package test.pkg

import android.app.Activity
import com.google.android.gms.instantapps.InstantApps

open class Base(val shown: Boolean)

class Derived(a: Activity) : Base(InstantApps.showInstallPrompt(a, null, 0, null)) {
    val lazyShown by lazy { InstantApps.showInstallPrompt(a, null, 0, null) }

    constructor(a: Activity, i: Int) : this(a) {
        InstantApps.showInstallPrompt(a, null, i, null)
    }

    companion object {
        lateinit var host: Activity
        val shared = InstantApps.showInstallPrompt(host, null, 0, null)
    }
}

enum class Entry(val shown: Boolean) {
    X(InstantApps.showInstallPrompt(Derived.host, null, 0, null)),
    Y(false) {
        override fun show() = InstantApps.showInstallPrompt(Derived.host, null, 0, null)
    };

    open fun show() = false
}

val getter get() = InstantApps.showInstallPrompt(Derived.host, null, 0, null)

fun shapes(a: Activity, n: Any?) {
    /* c */ InstantApps /* d */ . /* e */ showInstallPrompt /* f */ (a, null, 0, null)
    InstantApps.`showInstallPrompt`(a, null, 0, null)
    val é = "é😀"; InstantApps.showInstallPrompt(a, null, 0, é)
    println("é😀 ${"${InstantApps.showInstallPrompt(a, null, 0, null)}"}")
    label@ InstantApps.showInstallPrompt(a, null, 0, null)
    when (InstantApps.showInstallPrompt(a, null, 0, null)) {
        InstantApps.showInstallPrompt(a, null, 1, null) -> {}
        else -> !InstantApps.showInstallPrompt(a, null, 1, null)
    }
    fun local(b: Boolean = InstantApps.showInstallPrompt(a, null, 0, null)) = b
    println(n ?: InstantApps.showInstallPrompt(a, null, 0, null))
    (InstantApps::showInstallPrompt)(a, null, 0, null)
}
