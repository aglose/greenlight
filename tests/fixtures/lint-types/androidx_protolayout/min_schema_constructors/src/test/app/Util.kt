package test.app

import android.os.Build
import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200) fun need() = 1

open class Plain(f: () -> Unit) { init { f() } }

fun plain(f: () -> Unit) = f()

abstract class Gate { abstract fun open(): Boolean; fun ifOpen(f: () -> Unit) { if (open()) f() } }

object Sdk {
    val current = Build.VERSION.SDK_INT
    val t get() = Build.VERSION.SDK_INT >= 33
    val isAtLeastT: Boolean by lazy { Build.VERSION.SDK_INT >= 33 }
    fun atLeast(n: Int) = Build.VERSION.SDK_INT >= n
    inline fun onT(f: () -> Unit) { if (Build.VERSION.SDK_INT >= 33) f() }
}

val Int.isT get() = this >= 33

fun Int.orNewer(n: Int) = this >= n

interface Schema { val isAtLeastT: Boolean; fun isAtLeastT(): Boolean }

object Names { fun isTiramisuOrLater(n: Int) = n > 1; fun hasApi33() = false; fun runningOnT() = false; fun isT() = false; fun atLeastT() = Build.VERSION.SDK_INT >= 33 }
