package test

import android.os.Build.VERSION.SDK_INT
import androidx.annotation.RequiresApi

fun start(r: Runnable) = r.run()

fun objects() {
    if (SDK_INT >= 33) {
        val o = object : Runnable {
            val field = s200()
            val byLazy by lazy { s200() }
            val getter: Int get() = s200()
            var both: Int = s200()
                get() = s200()
                set(value) {
                    field = s200()
                }

            init {
                s200()
            }

            override fun run() {
                s200()
            }

            inner class In {
                val x = s200()

                fun f() = s200()
            }
        }
        class Local {
            val field = s200()
            val byLazy by lazy { s200() }
            val getter: Int get() = s200()

            init {
                s200()
            }

            fun f() = s200()
        }
        start(object : Runnable {
            val field = s200()

            override fun run() {
                s200()
            }
        })
    }
}

val topObject = if (SDK_INT >= 33) object : Runnable {
    val field = s200()
    val getter: Int get() = s200()

    override fun run() {
        s200()
    }
} else null

class Holder {
    val o = if (SDK_INT < 33) null else object : Runnable {
        val field = s200()
        val high = s300()

        override fun run() {
            s200()
        }
    }
}

fun exitThenObject() {
    if (SDK_INT < 33) return
    val o = object : Runnable {
        val field = s200()
        val getter: Int get() = s200()

        init {
            s200()
        }

        override fun run() {
            s200()
        }
    }
    class Local {
        val field = s200()
        val getter: Int get() = s200()

        init {
            s200()
        }

        fun f() = s200()
    }
}

fun annotatedObject() {
    val o = object : Runnable {
        @RequiresApi(33)
        val field = s200()

        @RequiresApi(33)
        val getter: Int get() = s200()

        @RequiresApi(33)
        override fun run() {
            s200()
        }
    }
}
