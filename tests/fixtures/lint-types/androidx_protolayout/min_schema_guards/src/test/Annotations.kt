package test

import android.annotation.SuppressLint
import android.annotation.TargetApi
import android.os.Build
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresApi(33)
fun requires33() {
    s200()
    s300()
}

@RequiresApi(api = 34)
fun requires34() {
    s200()
    s300()
    s400()
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
fun requiresCode() {
    s200()
    s300()
}

@TargetApi(33)
fun target() = s200()

@RequiresApi(30)
fun requires30() = s200()

@RequiresApi(33)
class Outer {
    val a = s200()

    @RequiresApi(30)
    fun lower() = s200()

    @RequiresApi(30)
    class Nested {
        @RequiresApi(21)
        fun f() = s200()

        fun g() = s200()
    }

    init {
        s200()
    }
}

@RequiresApi(30)
class Low {
    @RequiresApi(33)
    fun high() = s200()

    @RequiresApi(33)
    val a = s200()

    @get:RequiresApi(33)
    val b: Int get() = s200()

    val c: Int
        @RequiresApi(33) get() = s200()

    companion object {
        @RequiresApi(33)
        fun d() = listOf(1).map { s200() }
    }
}

class Mixed {
    @RequiresApi(33)
    @RequiresSchemaVersion(major = 1, minor = 300)
    fun both() {
        s200()
        s300()
        s400()
    }

    @RequiresApi(34)
    @RequiresSchemaVersion(major = 1, minor = 200)
    fun either() {
        s200()
        s300()
        s400()
    }

    fun local() {
        @RequiresApi(33)
        fun inner() = s200()

        @RequiresApi(33)
        val v = s200()

        @RequiresApi(33)
        class C {
            fun f() = s200()
        }
        val o = @RequiresApi(33) object : Runnable {
            override fun run() {
                s200()
            }
        }
    }
}

class Checks {
    @ChecksSdkIntAtLeast(api = 33)
    fun supported() = true

    @get:ChecksSdkIntAtLeast(api = 33)
    val flag: Boolean get() = true

    @ChecksSdkIntAtLeast(api = 33, lambda = 0)
    fun whenSupported(f: () -> Unit) = f()

    fun use() {
        if (supported()) s200()
        if (flag) s200()
        whenSupported { s200() }
    }
}

@SuppressLint("ProtoLayoutMinSchema")
fun suppressed() = s200()

@SuppressLint("NewApi")
fun notSuppressed() = s200()
