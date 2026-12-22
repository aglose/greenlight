package test.pkg

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat

lateinit var app: Context
private val topLevel = PendingIntent.getBroadcast(app, 0, Intent("x"), 0)

class KotlinReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {}
}

/** lint resolves a private property to its field and any other to its getter, which it does not follow. */
class Properties(private val ctx: Context, private val given: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)) {
    private val intent = Intent(ctx, KotlinReceiver::class.java)
    private val javaIntent = Intent(ctx, JavaReceiver::class.java)
    private val simple = PendingIntent.getBroadcast(ctx, 0, intent, 0)
    private var variable: PendingIntent? = PendingIntent.getService(ctx, 0, intent, 0)
    private val toJava = PendingIntent.getBroadcast(ctx, 0, javaIntent, 0)
    private val getter get() = PendingIntent.getBroadcast(ctx, 0, intent, 0)
    private var withSetter = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        set(value) { field = value }
    private val withGetter = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        get() = field
    private val lazy by lazy { PendingIntent.getBroadcast(ctx, 0, intent, 0) }
    private val activity = PendingIntent.getActivity(ctx, 0, intent, 0)
    private lateinit var late: PendingIntent
    private val chained = PendingIntent.getBroadcast(ctx, 0, intent, 0).also { println(it) }
    private val conditional = if (ctx == app) PendingIntent.getBroadcast(ctx, 0, intent, 0) else null
    internal val internal = PendingIntent.getBroadcast(ctx, 0, intent, 0)
    var privateSet = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        private set

    @JvmField
    val field = PendingIntent.getBroadcast(ctx, 0, intent, 0)

    fun build(other: Properties) {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(simple)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(this.simple)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(other.simple)
        NotificationCompat.Builder(ctx, "ch").setContentIntent((simple))
        NotificationCompat.Builder(ctx, "ch").apply { setContentIntent(simple) }
        NotificationCompat.Builder(ctx, "ch").setFullScreenIntent(variable, true)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(toJava)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(getter)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(withSetter)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(withGetter)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(lazy)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(activity)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(late)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(chained)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(conditional)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(internal)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(privateSet)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(field)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(given)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(topLevel)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(shared)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(Single.make())
    }

    fun reassigned() {
        variable = PendingIntent.getActivity(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(variable)
        late = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(late)
    }

    fun smartCast() {
        if (variable != null) NotificationCompat.Builder(ctx, "ch").setContentIntent(variable)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(variable!!)
    }

    companion object {
        private val shared = PendingIntent.getBroadcast(app, 0, Intent("x"), 0)
    }

    inner class Inner {
        fun build() = NotificationCompat.Builder(ctx, "ch").setContentIntent(simple)
    }

    private val inInitializer = NotificationCompat.Builder(ctx, "ch").setContentIntent(simple)

    fun local() = object : Runnable {
        private val own = PendingIntent.getBroadcast(ctx, 0, intent, 0)
        override fun run() {
            NotificationCompat.Builder(ctx, "ch").setContentIntent(own)
            NotificationCompat.Builder(ctx, "ch").setContentIntent(simple)
        }
    }
}

object Single {
    private val single = PendingIntent.getBroadcast(app, 0, Intent("x"), 0)
    fun make(): PendingIntent = single
    fun build() {
        NotificationCompat.Builder(app, "ch").setContentIntent(single)
    }
}

abstract class Generic<T>(ctx: Context) {
    private val simple = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)
    protected val shown = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)
    fun build() {
        NotificationCompat.Builder(app, "ch").setContentIntent(simple)
        NotificationCompat.Builder(app, "ch").setContentIntent(shown)
    }
}

class Constructor(
    private val ctx: Context,
    val shown: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0),
    plain: PendingIntent = PendingIntent.getService(ctx, 0, Intent("x"), 0),
    private val toJava: Intent = Intent(ctx, JavaReceiver::class.java),
) {
    val inInitializer = NotificationCompat.Builder(ctx, "ch").setContentIntent(plain)
    val shownInInitializer = NotificationCompat.Builder(ctx, "ch").setContentIntent(shown)
    val lazy by lazy { NotificationCompat.Builder(ctx, "ch").setContentIntent(shown) }

    init {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(plain)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(shown)
    }

    constructor(ctx: Context, code: Int) : this(ctx) {
        println(code)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(shown)
    }

    fun build(other: Constructor) {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(shown)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(other.shown)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, toJava, 0))
    }

    class Nested(other: Constructor) {
        val inInitializer = NotificationCompat.Builder(other.ctx, "ch").setContentIntent(other.shown)
    }
}

val publicIntent = Intent(app, JavaReceiver::class.java)
private val privateIntent = Intent(app, JavaReceiver::class.java)

/** The `Intent` of a public property is its getter's: lint does not follow it to the class. */
class Intents(private val ctx: Context) {
    val public = Intent(ctx, JavaReceiver::class.java)
    internal var internal = Intent(ctx, JavaReceiver::class.java)
    private val private = Intent(ctx, JavaReceiver::class.java)
    private val getter = Intent(ctx, JavaReceiver::class.java)
        get() = field

    @JvmField
    val field = Intent(ctx, JavaReceiver::class.java)

    fun build() {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, public, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, internal, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, private, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, getter, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, field, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, publicIntent, 0))
        NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, privateIntent, 0))
    }
}

open class Outer(private val ctx: Context) {
    private val pending = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)
    private val other: PendingIntent? = null

    /** In an accessor, `field` is the property's field: here one that names the Java class. */
    val intent = Intent(ctx, JavaReceiver::class.java)
        get() {
            NotificationCompat.Builder(ctx, "ch").setContentIntent(PendingIntent.getBroadcast(ctx, 0, field, 0))
            return field
        }

    fun shadowed(pending: PendingIntent) {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pending)
        NotificationCompat.Builder(ctx, "ch").setContentIntent(this.pending)
        run {
            val other = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)
            NotificationCompat.Builder(ctx, "ch").setContentIntent(other)
            NotificationCompat.Builder(ctx, "ch").setContentIntent(this.other)
        }
    }

    class Inside(private val ctx: Context) {
        private val pending = PendingIntent.getActivity(ctx, 0, Intent("x"), 0)
        fun build(outer: Outer) {
            NotificationCompat.Builder(ctx, "ch").setContentIntent(pending)
            NotificationCompat.Builder(ctx, "ch").setContentIntent(outer.pending)
        }
    }
}

class Sub(ctx: Context) : Outer(ctx) {
    val pending: PendingIntent = PendingIntent.getBroadcast(ctx, 0, Intent("x"), 0)
    fun build(ctx: Context) {
        NotificationCompat.Builder(ctx, "ch").setContentIntent(pending)
        NotificationCompat.Builder(ctx, "ch").setContentIntent((this as Sub).pending)
    }
}

private val Context.extension get() = PendingIntent.getBroadcast(this, 0, Intent("x"), 0)

fun extension(ctx: Context) {
    NotificationCompat.Builder(ctx, "ch").setContentIntent(ctx.extension)
}
