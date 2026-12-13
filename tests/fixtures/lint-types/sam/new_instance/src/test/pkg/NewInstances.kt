package test.pkg

import android.app.Service
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.IBinder
import android.view.View

class MyAttachListener : View.OnAttachStateChangeListener {
    override fun onViewAttachedToWindow(v: View) {}
    override fun onViewDetachedFromWindow(v: View) {}
}

class MyRunnable : Runnable {
    override fun run() {}
}

fun interface Callback {
    fun call()
}

interface TwoMethods {
    fun a()
    fun b()
}

class Registry {
    fun addCallback(c: Callback) {}
    fun removeCallback(c: Callback) {}
    fun addTwo(t: TwoMethods) {}
    fun removeTwo(t: TwoMethods) {}
}

class WorkService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null
}

class NewInstances(private val app: Context, private val handler: Handler, private val view: View, private val registry: Registry) {
    fun cases() {
        // A SAM constructor: a functional interface.
        handler.removeCallbacks(Runnable { })
        registry.removeCallback(Callback { })
        // Classes, not functional interfaces.
        handler.removeCallbacks(MyRunnable())
        view.removeOnAttachStateChangeListener(MyAttachListener())
        app.stopService(Intent(app, WorkService::class.java))
        registry.removeTwo(object : TwoMethods {
            override fun a() {}
            override fun b() {}
        })
    }
}
