package devices

import java.lang.reflect.Method

interface Log { fun d(s: String) }
open class Foo
class Vm(private val app: android.app.Application) {
    private val clazz: Class<*>? = try { Class.forName("a.b.Try") } catch (e: ClassNotFoundException) { null }
    private val method: Method? by lazy { runCatching { clazz?.getMethod("vm1", String::class.java) }.getOrNull() }
    private val method2 by lazy(LazyThreadSafetyMode.NONE) { clazz?.getMethod("vm2") }
    private val method3: Method? = clazz?.getDeclaredMethod("vm3")?.apply { isAccessible = true }
    private val method4 = app.javaClass.getDeclaredMethod("vm4")
    private val f1 = android.view.View::class.java.getDeclaredField("mParent").apply { isAccessible = true }
    private val f2 = Foo::class.java.getDeclaredField("f2").apply { isAccessible = true }
    fun call(o: Any?) { method?.invoke(o, "x"); method2?.invoke(o); method3!!.invoke(o); f2.get(o) }
    fun isSamsung(): Boolean = try { Class.forName("com.samsung.android.Sdk"); true } catch (_: Throwable) { false }
    fun hasGms() = runCatching { Class.forName("com.google.android.gms.Common") }.isSuccess
    fun sysProp(k: String): String? = try { val c = Class.forName("android.os.SystemProperties"); val g = c.getMethod("get", String::class.java); g.invoke(null, k) as? String } catch (e: Exception) { null }
    fun hidden(k: String): String { val c = Class.forName("com.miui.Props"); val g = c.getDeclaredMethod("get", String::class.java, String::class.java); return g.invoke(c, k, "") as String }
    fun status() { val sb = app.getSystemService("statusbar"); val c = Class.forName("android.app.StatusBarManager"); c.getMethod("expand").invoke(sb) }
    fun status2() { val sb = app.getSystemService("statusbar"); sb.javaClass.getMethod("expand2").invoke(sb) }
    fun act() = Class.forName("android.app.ActivityThread").getMethod("currentApplication").invoke(null) as android.app.Application
    fun nested() { val r = Class.forName("com.x.R\$drawable"); r.fields.map { it.name to it.getInt(null) } }
    fun build() = Class.forName("${app.packageName}.BuildConfig").getField("DEBUG").get(null) as Boolean
    fun <T> inst(c: Class<T>): T = c.getConstructor(android.app.Application::class.java).newInstance(app)
    fun <T : Foo> inst2(c: Class<T>): T = c.getConstructor(android.app.Application::class.java).newInstance(app)
    inline fun <reified T : Foo> bind(i: android.view.LayoutInflater): T = T::class.java.getMethod("inflate", android.view.LayoutInflater::class.java).invoke(null, i) as T
    fun vb(i: android.view.LayoutInflater) { val t = (javaClass.genericSuperclass as java.lang.reflect.ParameterizedType).actualTypeArguments[0] as Class<Foo>; t.getMethod("inflate", android.view.LayoutInflater::class.java).invoke(null, i) }
    fun vb2(i: android.view.LayoutInflater) { val t = (javaClass.genericSuperclass as java.lang.reflect.ParameterizedType).actualTypeArguments[0] as Class<*>; t.getMethod("inflate2", android.view.LayoutInflater::class.java).invoke(null, i) }
    fun leak() { for (n in arrayOf("mCurRootView", "mServedView")) { val f = app.javaClass.getDeclaredField(n); f.isAccessible = true; f.get(app) } }
    fun leak2() { arrayOf("mCurRootView").forEach { n -> val f = app.javaClass.getDeclaredField(n); f.get(app) } }
    fun fact(name: String, vararg args: Any): Any { val c = Class.forName(name); val k = c.constructors.first { it.parameterTypes.size == args.size }; return k.newInstance(*args) }
    fun setF(o: Any, v: Any?) { val f = o.javaClass.getDeclaredField("setF"); f.isAccessible = true; f.set(o, v) }
    fun setG(o: Any, v: Any?) = o::class.java.getDeclaredField("setG").run { isAccessible = true; set(o, v) }
    fun setH(o: Any, v: Any?) = o::class.java.getDeclaredField("setH").let { it.isAccessible = true; it.get(o) }
}
