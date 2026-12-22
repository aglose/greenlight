@file:Suppress("unused")

package test.fake

import android.annotation.SuppressLint
import android.annotation.TargetApi
import android.os.Build
import android.os.Build.VERSION.SDK_INT
import android.os.Build.VERSION_CODES.*
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200)
fun need() = 1

class U {
    companion object {
        @JvmStatic fun f() = need()
        @JvmStatic fun g() = need()
        @JvmStatic fun <T> h(t: T) = need()
        @JvmStatic @JvmOverloads fun i(n: Int = need()) = need()
        @JvmStatic @JvmName("jj") fun j() = need()
        @JvmStatic external fun k(n: Int = need())
        @JvmStatic var v: Int
            get() = need()
            set(value) { need() }
        @JvmStatic @Suppress("ProtoLayoutMinSchema") fun l() = need()
        @JvmStatic private fun m(f: () -> Int = { need() }) = f()
    }
}

annotation class JvmStatic
