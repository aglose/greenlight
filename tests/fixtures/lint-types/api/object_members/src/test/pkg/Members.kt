package test.pkg

import android.os.Build
import android.view.View

fun start(r: Runnable) = r.run()

// The members of an object literal are inside the checks around it, those of a class are not.
fun members(view: View) {
    if (Build.VERSION.SDK_INT >= 26) {
        val o = object : Runnable {
            val field = view.getTooltipText()
            val byLazy by lazy { view.getTooltipText() }
            val getter: CharSequence? get() = view.getTooltipText()
            val nested = if (Build.VERSION.SDK_INT >= 24) 1 else 2
            val nestedGetter: Int get() = if (Build.VERSION.SDK_INT >= 24) 1 else 2

            init {
                view.getTooltipText()
            }

            override fun run() {
                view.getTooltipText()
                if (Build.VERSION.SDK_INT >= 24) println()
            }
        }
        start(object : Runnable {
            val field = view.getTooltipText()

            override fun run() {
                view.getTooltipText()
            }
        })
        class Local {
            val field = view.getTooltipText()
            val getter: CharSequence? get() = view.getTooltipText()
            val nested = if (Build.VERSION.SDK_INT >= 24) 1 else 2
            val nestedGetter: Int get() = if (Build.VERSION.SDK_INT >= 24) 1 else 2

            fun f() = view.getTooltipText()
        }
    }
}

class Holder(val view: View) {
    val o = if (Build.VERSION.SDK_INT < 26) null else object : Runnable {
        val field = view.getTooltipText()
        val nested = if (Build.VERSION.SDK_INT >= 24) 1 else 2

        override fun run() {
            view.getTooltipText()
        }
    }
}
