package test.pkg.props

import android.app.Activity
import android.graphics.Paint
import android.graphics.Point
import android.widget.TextView
import androidx.annotation.GuardedBy
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.locks.ReentrantLock

open class Named(n: String) : Thread(n) {
    override fun getId() = 1L
    fun getMine() = 1
}

class JavaProps(private val tv: TextView, private val conn: HttpURLConnection) {
    private val lock = Any()
    @GuardedBy("lock") private var url: URL? = null
    @GuardedBy("lock") private var isEnabled = true
    @GuardedBy("lock") private var text: CharSequence = ""
    @GuardedBy("lock") private var id = 0L
    @GuardedBy("lock") private var mine = 0
    @GuardedBy("lock") private var x = 0
    @GuardedBy("lock") private var color = 0
    @GuardedBy("lock") private var window: Any? = null
    @GuardedBy("lock") private var isHeldByCurrentThread = false
    @GuardedBy("lock") private var holdCount = 1
    @GuardedBy("lock") private var uRL = 1
    @GuardedBy("lock") private var enabled = true
    @GuardedBy("lock") private var gravity = 1
    @GuardedBy("lock") private var cause: Throwable? = null
    @GuardedBy("lock") private var message = ""
    @GuardedBy("lock") private var stackTrace = 1
    @GuardedBy("lock") private var bytes = ByteArray(1)
    @GuardedBy("lock") private var empty = true
    @GuardedBy("lock") private var size = 1
    @GuardedBy("lock") private var keys = 1
    @GuardedBy("lock") private var values = 1
    @GuardedBy("lock") private var entries = 1
    @GuardedBy("lock") private var entrySet = 1
    @GuardedBy("lock") private var length = 1
    @GuardedBy("lock") private var name = ""
    @GuardedBy("lock") private var ordinal = 1
    @GuardedBy("lock") private var declaringClass = 1
    @GuardedBy("lock") private var javaClass = 1
    @GuardedBy("lock") private var `class` = 1

    fun a() = conn.apply { url; uRL }
    fun b() = tv.apply { isEnabled; text; text = "x"; enabled; gravity = 1; gravity; id }
    fun c() = Named("x").apply { id; mine; name }
    fun d() = with(Point(1, 2)) { x }
    fun e() = Paint().apply { color = x }
    fun f(a: Activity) = a.run { window; window?.toString() }
    fun g() = ReentrantLock().run { isHeldByCurrentThread || holdCount > 1 }
    fun h(t: Throwable) = t.run { cause; message; stackTrace; "$message $cause" }
    fun i(t: Exception) = t.apply { cause; message; stackTrace }
    fun j() = "x".run { bytes; empty; length }
    fun k(m: HashMap<String, String>) = m.run { size; keys; values; entries; empty; entrySet }
    fun k2(m: java.util.ArrayList<String>) = m.run { size; empty; first() }
    fun l(e: Thread.State) = e.run { name; ordinal; declaringClass; javaClass; `class` }
    fun m(b: StringBuilder) = b.run { length; bytes }
    fun n(b: java.nio.file.Path) = b.run { name; first() }
    fun first() = 1

    inner class Sub : Activity() {
        fun q() { window; name; title; url }
        val z get() = window
    }
}

class OwnView(a: Activity) : TextView(a) {
    private val lock = Any()
    @GuardedBy("lock") private val url = 1
    @GuardedBy("lock") private val text2 get() = text
    @GuardedBy("this") private var tag2: Any? = null
    fun x() { url; text2; tag2 = tag; this.tag2; apply { tag2 } }
    override fun getTag(): Any? = tag2
}

@get:GuardedBy("topLock") val Thread.name: String get() = "x"
@get:GuardedBy("topLock") val Thread.other: String get() = "x"
@get:GuardedBy("topLock") val threadId get() = 1L
@get:GuardedBy("topLock") val priority get() = 1
private val topLock = Any()
fun useTop(t: Thread) { t.name; t.other; t.run { name; other; threadId; priority } }
