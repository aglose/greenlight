package loader

import android.app.Activity
import android.content.Context
import android.os.Build
import android.util.Log
import android.view.View
import java.lang.reflect.*
import kotlin.reflect.KClass
import kotlin.reflect.KFunction

annotation class Inject
abstract class Vm
class MyVm(val c: Context) : Vm()
interface Plugin { fun start(c: Context) }
data class Cfg(val cls: String, val m: String = "run")
sealed class Res<out T> { class Ok<T>(val v: T) : Res<T>(); class Err(val e: Throwable) : Res<Nothing>() }

object Loader {
    private const val TAG = "Loader"
    private const val PKG = "com.acme.plugins"
    private val names = listOf("$PKG.One", "$PKG.Two")
    @Volatile private var inst: Any? = null
    private val cache = mutableMapOf<String, Class<*>>()

    fun r01(ctx: Context): List<Plugin> = names.mapNotNull { n -> try { Class.forName(n).getDeclaredConstructor().newInstance() as Plugin } catch (e: Exception) { Log.w(TAG, e); null } }
    fun r02(): Any = inst ?: synchronized(this) { inst ?: Class.forName("$PKG.R02").newInstance().also { inst = it } }
    fun r03(n: String) = cache.getOrPut(n) { Class.forName("$PKG.$n") }
    fun r04(n: String) = Class.forName(PKG + "." + n).kotlin.objectInstance
    fun r05(c: Cfg) { val k = Class.forName(c.cls); k.getMethod(c.m).invoke(null) }
    fun r06(c: Cfg) { val (cls, m) = c; Class.forName(cls).getMethod(m).invoke(null) }
    fun r07(c: KClass<out Vm>, ctx: Context) = c.java.getConstructor(Context::class.java).newInstance(ctx)
    fun <T : Vm> r08(c: KClass<T>, ctx: Context): T = c.java.constructors.first().newInstance(ctx) as T
    fun <T : Vm> r09(c: Class<T>, ctx: Context): T = try { c.getConstructor(Context::class.java).newInstance(ctx) } catch (e: NoSuchMethodException) { c.newInstance() }
    inline fun <reified T : Vm> r10(ctx: Context): T = T::class.java.getConstructor(Context::class.java).newInstance(ctx)
    inline fun <reified T> r11(): T = T::class.java.newInstance()
    fun r12(o: Any) = o.javaClass.declaredFields.onEach { it.isAccessible = true }.associate { it.name to it.get(o) }
    fun r13(o: Any) = o::class.java.declaredFields.filter { it.isAnnotationPresent(Inject::class.java) }.forEach { it.set(o, null) }
    fun r14(a: Activity) { a.javaClass.declaredMethods.filter { m -> m.name.startsWith("on") }.forEach { it.invoke(a) } }
    fun r15(v: View) { View::class.java.getDeclaredMethod("computeScroll").apply { isAccessible = true }.invoke(v) }
    fun r16(v: View) { val f = View::class.java.getDeclaredField("mListenerInfo"); f.isAccessible = true; val li = f.get(v); li.javaClass.getDeclaredField("mOnClickListener").get(li) }
    fun r17() = if (Build.VERSION.SDK_INT >= 28) Class.forName("a.b.R17") else null
    fun r18() = when { Build.VERSION.SDK_INT >= 28 -> Class.forName("a.b.R18"); else -> Class.forName("a.b.R18b") }
    fun r19(n: String?) = n?.let { Class.forName(it) }
    fun r20(n: String?) = n?.let(Class<*>::forName)
    fun r21(n: String?) = n?.takeIf { it.isNotBlank() }?.let { Class.forName(it).asSubclass(Plugin::class.java).getDeclaredConstructor().newInstance() }
    fun r22(l: ClassLoader) = l.loadClass("a.b.R22").getMethod("r22", Int::class.javaPrimitiveType, String::class.java)
    fun r23(l: ClassLoader) = l.loadClass("a.b.R23")
    fun r24() = Thread.currentThread().contextClassLoader?.loadClass("a.b.R24")
    fun r25() = Class.forName("a.b.R25", false, javaClass.classLoader)
    fun r26() = Class.forName("a.b.R26", true, null).enumConstants
    fun r27() = java.lang.reflect.Proxy.newProxyInstance(javaClass.classLoader, arrayOf(Class.forName("a.b.R27"))) { p, m, a -> m.invoke(p, *a) }
    fun r28(m: Method, o: Any) = m.declaringClass.getMethod("r28").invoke(o)
    fun r29(f: Field, o: Any) = f.type.getMethod("r29").invoke(f.get(o))
    fun r30(o: Any) { var c: Class<*>? = o.javaClass; while (c != null) { try { c.getDeclaredField("r30"); break } catch (e: NoSuchFieldException) { c = c.superclass } } }
    tailrec fun r31(c: Class<*>?, n: String): Field? { c ?: return null; return c.declaredFields.find { it.name == n } ?: r31(c.superclass, n) }
    tailrec fun r32(c: Class<*>?): Field? { c ?: return null; return c.declaredFields.find { it.name == "r32" } ?: r32(c.superclass) }
    fun r33(k: KFunction<*>) = k.parameters
    fun r34(): Method? = kotlin.runCatching { MyVm::class.java.getMethod("r34") }.getOrNull()
    fun r35() = MyVm::class.java.getMethod("getC").invoke(null)
    fun r36() = Array<Any>::class.java.getMethod("r36")
    fun r37() = IntArray::class.java.getMethod("r37")
    fun r38() = Res.Ok::class.java.getMethod("r38")
    fun r39() = Map.Entry::class.java.getMethod("r39")
    fun r40() = (MyVm::class.java as Class<out Vm>).getMethod("r40")
    fun r41(o: Any) { when (o) { is MyVm -> o.javaClass.getMethod("r41"); is String -> o.javaClass.getMethod("r41b"); else -> {} } }
    fun r42(o: Vm?) { if (o != null) o.javaClass.getMethod("r42").invoke(o) }
    fun r43(o: Vm?) { o?.javaClass?.getMethod("r43")?.invoke(o) }
    fun r44(o: Vm) { o.apply { javaClass.getMethod("r44").invoke(this) } }
    fun r45() { javaClass.getMethod("r45").invoke(this); this.javaClass.getMethod("r45b"); this::class.java.getMethod("r45c") }
    fun r46() { Loader::class.java.getMethod("r46"); Loader.javaClass.getMethod("r46b") }
    fun r47(ctx: Context) { val id = Class.forName(ctx.packageName + ".R\$id").getField("r47").getInt(null) }
    fun r48(ctx: Context) { val f = Class.forName(ctx.packageName + ".R\$id").fields; for (x in f) x.getInt(null) }
    @Throws(ClassNotFoundException::class) fun r49() { Class.forName("a.b.R49") }
    suspend fun r50() { Class.forName("a.b.R50") }
    private fun Class<*>.has(n: String) = methods.any { it.name == n }
    fun r51(c: Class<*>) = c.has("r51")
    operator fun invoke(n: String) = Class.forName(n)
    val r52: (String) -> Class<*> = { Class.forName(it) }
    val r53: (String) -> Class<*> = Class<*>::class.java.let { { n -> Class.forName(n) } }
    fun r54() { val name: String by lazy { "a.b.R54" }; Class.forName(name) }
    fun r55(vararg n: String) = n.map { Class.forName(it) }
    fun r56(vararg n: String) { Class.forName(n[0]); Class.forName(n.first()) }
    fun r57(b: Boolean) { val n = if (b) "a.b.R57" else "a.b.R57b"; Class.forName(n) }
    fun r58(b: Boolean) { var n = "a.b.R58"; if (b) n = "a.b.R58b"; Class.forName(n) }
    fun r59(b: Boolean) { var n = "a.b.R59"; if (b) { n = "a.b.R59b" } else { n = "a.b.R59c" }; Class.forName(n) }
    fun r60(i: Int) { val n = when (i) { 1 -> "a.b.R60"; else -> "a.b.R60b" }; Class.forName(n) }
    fun r61(n: String = "a.b.R61") { Class.forName(n) }
    fun r62(n: String) { val s = n.ifEmpty { "a.b.R62" }; Class.forName(s) }
    fun r63(n: String?) { Class.forName(n ?: "a.b.R63") }
    fun r64(n: String?) { Class.forName(n ?: return) }
    fun r65(n: String?) { Class.forName(requireNotNull(n)); Class.forName(n!!); Class.forName(checkNotNull(n) { "x" }) }
}
