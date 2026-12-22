package obj

import src.Foo
import src.Bar

object Reg {
    val pub = Foo::class.java
    val pubW: Class<*> = Foo::class.java
    private val priv: Class<*> = Foo::class.java
    private val str = "java.lang.String"
    private val plat = Class.forName("android.app.ActivityThread")
    private val platM = plat.getMethod("currentActivityThread")
    private val hid by lazy { Class.forName("android.app.ActivityThread").getDeclaredMethod("x") }
    private val classes = mapOf("a" to Foo::class.java)
    private val opt: Class<*>? = try { Class.forName("a.b.Opt") } catch (_: Throwable) { null }
    private val opt2: Class<*>? = tryLoad("a.b.Opt2")
    private fun tryLoad(n: String): Class<*>? = try { Class.forName(n) } catch (_: Throwable) { null }
    lateinit var late: Class<*>
    private var cache: Class<*>? = null
    fun c01() { pub.getMethod("c01") }
    fun c02() { pubW.getMethod("c02") }
    fun c03() { priv.getMethod("c03") }
    fun c04() { plat.getMethod("c04").invoke(null) }
    fun c05() { classes["a"]!!.getMethod("c05") }
    fun c06() { opt?.getMethod("c06") }
    fun c07() { opt2?.getMethod("c07") }
    fun c08() { if (cache == null) cache = Class.forName("a.b.C08"); cache!!.getMethod("c08") }
    fun c09() { cache = cache ?: Class.forName("a.b.C09"); cache!!.getMethod("c09") }
    fun c10() { val c = cache ?: Class.forName("a.b.C10").also { cache = it }; c.getMethod("c10") }
    fun c11() { late = Foo::class.java; late.getMethod("c11") }
    fun c12() { if (opt != null) opt.getMethod("c12") }
    fun c13() { opt?.let { c -> c.getMethod("c13") } }
    fun c14() { opt?.run { getMethod("c14") } }
    fun c15() { Class.forName(str).getMethod("c15") }
    fun c16() { val t = Class.forName("android.app.ActivityThread"); val m = t.getMethod("currentApplication"); m.invoke(null) }
    fun c17() { Class.forName("com.android.internal.os.PowerProfile").getConstructor(android.content.Context::class.java).newInstance(null) }
    fun c18() { Class.forName("com.android.internal.os.PowerProfile") }
    fun c19() { Class.forName("com.android.vending.X") }
    fun c20() { Class.forName("com.google.android.gms.X").getMethod("c20") }
    fun c21() { Class.forName("org.json.JSONObject") }
    fun c22() { Class.forName("org.chromium.X").getMethod("c22") }
    fun c23() { Class.forName("libcore.io.Memory").getMethod("c23") }
    fun c24() { Class.forName("sun.misc.Unsafe").getDeclaredField("theUnsafe").get(null) }
    fun c25() { Class.forName("kotlin.Unit").getField("INSTANCE").get(null) }
    fun c26() { Class.forName("android.os.SystemProperties").getMethod("get", String::class.java).invoke(null, "x") as String }
    fun c27() { Class.forName("com.sec.Foo").getMethod("get", String::class.java).invoke(null, "x") as? String }
    fun c28() { Class.forName("com.android.internal.util.X").getMethod("c28") }
    fun c29() { Class.forName("java.lang.reflect.Proxy").newInstance() }
    fun c30() { Class.forName("android.view.View\$ListenerInfo").getDeclaredField("x") }
    fun c31() { android.view.View::class.java.getDeclaredField("mListenerInfo").get(null) }
    fun c32() { Class.forName("com.google.common.base.X").declaredFields.forEach { it.isAccessible = true } }
    fun c33() { Class.forName("org.xmlpull.v1.XmlPullParser").getMethod("c33") }
    fun c34() { Class.forName("com.android.internal.R\$dimen").getField("status_bar_height").get(null) }
    fun c35() { Class.forName("com.android.internal.R\$dimen").newInstance() }
}
