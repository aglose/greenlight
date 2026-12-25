package test.pkg

import android.app.Activity
import android.app.Notification
import android.app.Service
import android.content.Intent
import android.os.IBinder
import android.view.View
import org.junit.Ignore

object R {
    object id {
        const val title = 1
        const val body = 2
    }
}

class AdvTests {
    @Ignore
    fun missingReason() {}

    @Ignore("TODO")
    fun todoReason() {}

    @Ignore("Flaky on CI #123")
    fun goodReason() {}

    // Tracked in bug #456
    @Ignore
    fun commentReason() {}
}

class AdvActivity : Activity() {
    fun bind() {
        val a: View = findViewById(R.id.title)
        val b: View = findViewById(R.id.title)
        val c: View = findViewById(R.id.body)
        println(a.toString() + b + c)
    }
}

class AdvService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    fun run(n: Notification) {
        startForeground(0, n)
        this.startForeground(1 - 1, n)
        startForeground(1, n)
    }
}
