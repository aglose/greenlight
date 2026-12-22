package test.pkg

import android.annotation.SuppressLint
import androidx.annotation.GuardedBy

class Suppressed {
    private val lock = Any()
    private var varLock = Any()

    @SuppressLint("GuardedBy")
    @GuardedBy("lock")
    var a = 0

    @GuardedBy("lock")
    @get:SuppressLint("GuardedBy")
    var b = 0

    @GuardedBy("lock")
    var c = 0
        @SuppressLint("GuardedBy") get
        @SuppressLint("GuardedBy") set

    @GuardedBy("lock")
    var c2 = 0
        // noinspection GuardedBy
        get
        // noinspection GuardedBy
        set

    // noinspection GuardedBy
    @GuardedBy("lock")
    var d = 0

    @GuardedBy("nowhere")
    @Suppress("GuardedBy")
    var e = 0

    //noinspection GuardedBy
    @GuardedBy("nowhere")
    fun f() = 1

    @GuardedBy("nowhere") // noinspection GuardedBy
    fun g() = 1

    @GuardedBy("varLock")
    //noinspection GuardedBy
    fun h() = 1

    @GuardedBy("lock")
    fun guarded() = 1

    @SuppressLint("GuardedBy")
    fun s1() = guarded()

    fun s2() {
        // noinspection GuardedBy
        guarded()
        //noinspection GuardedBy
        val x = guarded()
        @SuppressLint("GuardedBy")
        val y = guarded()
        @SuppressLint("GuardedBy") val z = guarded(); guarded()
        @Suppress("AndroidLintGuardedBy") guarded()
        @Suppress("guardedby") guarded()
        @Suppress("all") guarded()
        @Suppress("GuardedBy") guarded()
        foo(
            // noinspection GuardedBy
            guarded(),
            guarded(),
        )
    }

    fun foo(a: Int, b: Int) = a + b

    fun s3() {
        //noinspection GuardedBy
        listOf(1).forEach {
            guarded()
        }
        @SuppressLint("GuardedBy")
        fun loc() = guarded()
        loc()
    }

    @SuppressLint("GuardedBy")
    class N(val s: Suppressed) { fun q() = s.guarded() }
}
