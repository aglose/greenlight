package hidden

import java.lang.reflect.*
import android.util.Log

object Hidden {
    private const val TAG = "x"
    private var sGet: Method? = null
    private val sMap = HashMap<String, Method>()
    private val cache = mutableMapOf<String, Class<*>>()

    fun get(key: String): String? {
        var ret: String? = null
        try {
            val cl = Class.forName("a.b.Props")
            val get = cl.getMethod("get", String::class.java)
            ret = get.invoke(cl, key) as String
        } catch (e: ClassNotFoundException) {
            Log.w(TAG, e)
        } catch (e: Exception) { }
        return ret
    }
    fun cls(n: String): Class<*> = cache.getOrPut(n) { Class.forName(n) }
    fun meth(n: String): Method = sMap.getOrPut(n) { cls("a.b.X").getDeclaredMethod(n).apply { isAccessible = true } }
    fun lit(): Method = sMap.getOrPut("x") { Class.forName("a.b.Lit").getDeclaredMethod("lit").apply { isAccessible = true } }
    fun inst(name: String): Any? = try { Class.forName(name).newInstance() } catch (e: Throwable) { null }
    fun inst2(name: String): Any? = try { Class.forName(name).getDeclaredConstructor().newInstance() } catch (e: Throwable) { null }
    fun <T> inst3(name: String): T? = try { @Suppress("UNCHECKED_CAST") Class.forName(name).getDeclaredConstructor().newInstance() as T } catch (e: Throwable) { null }
    fun handler(): InvocationHandler = InvocationHandler { p, m, a -> m.invoke(p, *(a ?: emptyArray())) }
    fun handler2(o: Any) = Proxy.newProxyInstance(o.javaClass.classLoader, o.javaClass.interfaces) { _, m, a -> m.invoke(o, *a) }
    fun superField(o: Any, n: String): Field? { var c: Class<*>? = o.javaClass; while (c != null) { try { return c.getDeclaredField(n) } catch (e: NoSuchFieldException) { c = c.superclass } }; return null }
    fun superField2(o: Any): Field? { var c: Class<*>? = o.javaClass; while (c != null) { try { return c.getDeclaredField("sf2") } catch (e: NoSuchFieldException) { c = c.superclass } }; return null }
    fun superField3(o: Any): Any? { var c: Class<*>? = o.javaClass; while (c != null) { for (f in c.declaredFields) { f.isAccessible = true; f.get(o) }; c = c.superclass }; return null }
    inline fun <reified T> field(o: Any, n: String): T { val f = o.javaClass.getDeclaredField("fieldn"); f.isAccessible = true; return f.get(o) as T }
    inline fun <reified T : Any> prop(o: T, n: String): Any? = T::class.java.getDeclaredField("propn").run { isAccessible = true; get(o) }
    fun setter(o: Any) { o::class.java.getMethod("setX", Int::class.java).invoke(o, 1) }
    fun setter2(o: Any) { o::class.java.methods.firstOrNull { it.name == "setY" }?.invoke(o, 1) }
    fun binder() { Class.forName("android.os.ServiceManager").getMethod("getService", String::class.java).invoke(null, "x") }
    fun comp() { val k = Class.forName("a.b.Comp"); k.getDeclaredField("Companion").get(null).javaClass.getMethod("foo").invoke(null) }
    fun chain() { Class.forName("a.b.Chain").getMethod("getInstance").invoke(null)!!.javaClass.getMethod("run").invoke(null) }
    fun chain2() { Class.forName("a.b.Chain2").getMethod("getInstance").invoke(null).let { it!!::class.java.getMethod("run").invoke(it) } }
    fun two() { val a = Class.forName("a.b.Two"); val m1 = a.getMethod("one"); val m2 = a.getMethod("two"); m2.invoke(m1.invoke(null)); }
    fun shadow() { val m = Class.forName("a.b.S").getMethod("s"); run { val m = Class.forName("a.b.S2").getMethod("s2"); m.invoke(null) }; m.invoke(null) }
    fun annotated() { @Suppress("X") val m = Class.forName("a.b.Ann").getMethod("ann"); m.invoke(null) }
    fun labeled() { lab@ for (i in 0..1) { val m = Class.forName("a.b.Lab").getMethod("lab"); m.invoke(null); continue@lab } }
    fun exists(n: String) = try { Class.forName(n); true } catch (e: ClassNotFoundException) { false }
    fun exists2() = runCatching { Class.forName("a.b.Ex2") }.isSuccess
    fun exists3(l: ClassLoader) = runCatching { Class.forName("a.b.Ex3", false, l) }.isSuccess
}
