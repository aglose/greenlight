package real

import android.app.Activity
import android.content.Context
import android.os.Build
import android.util.Log
import android.view.View
import androidx.annotation.keep.*
import java.lang.reflect.*
import other.*
import other.Names as NN

interface Plugin { fun start() }
class Loader(private val context: Context) {
    private val cache = HashMap<String, Class<*>>()
    private var method: Method? = null
    private lateinit var field: Field

    fun s01(key: String): String? {
        try {
            val c = Class.forName("android.os.SystemProperties")
            val get = c.getMethod("get", String::class.java)
            return get.invoke(c, key) as String
        } catch (e: Exception) {
            return null
        }
    }
    fun s02(): Boolean = try {
        Class.forName("com.example.debug.Tool")
        true
    } catch (e: ClassNotFoundException) { false }
    fun s03(name: String): Plugin? {
        val clazz = cache.getOrPut(name) { Class.forName(name) }
        return clazz.getDeclaredConstructor().newInstance() as? Plugin
    }
    fun s04(name: String): Plugin {
        val clazz = context.classLoader.loadClass(name)
        val ctor = clazz.getConstructor(Context::class.java)
        ctor.isAccessible = true
        return ctor.newInstance(context) as Plugin
    }
    fun s05(view: View) {
        val f = View::class.java.getDeclaredField("mListenerInfo")
        f.isAccessible = true
        val info = f.get(view) ?: return
        val l = info.javaClass.getDeclaredField("mOnClickListener")
        l.isAccessible = true
        l.get(info)
    }
    fun s06(a: Activity) {
        val m = a.javaClass.methods.firstOrNull { it.name == "onThing" && it.parameterCount == 1 }
        m?.invoke(a, 1)
    }
    fun s07(target: Any, name: String) {
        var c: Class<*>? = target.javaClass
        while (c != null) {
            try {
                val f = c.getDeclaredField("hidden")
                f.isAccessible = true
                f.get(target)
                return
            } catch (e: NoSuchFieldException) {
                c = c.superclass
            }
        }
    }
    fun s08() {
        if (method == null) {
            method = Foo::class.java.getDeclaredMethod("x")
            method!!.isAccessible = true
        }
        method!!.invoke(Foo())
    }
    fun s09() {
        field = Foo::class.java.getDeclaredField("y").apply { isAccessible = true }
        field.get(null)
    }
    fun s10(): Any? {
        val clazz = Class.forName("a.b.S10")
        val companion = clazz.getField("Companion").get(null)
        val create = companion.javaClass.getMethod("create")
        return create.invoke(companion)
    }
    fun s11(): Any? = Class.forName("a.b.S11").getDeclaredField("INSTANCE").get(null)
    fun s12() {
        val clazz = Class.forName("a.b.S12")
        val a = clazz.getMethod("a")
        val b = clazz.getMethod("b", Int::class.javaPrimitiveType)
        a.invoke(null)
        b.invoke(null, 1)
        a.invoke(null)
    }
    fun s13() {
        val clazz = Class.forName("a.b.S13")
        clazz.methods.filter { it.name.startsWith("test") }.forEach { it.invoke(null) }
    }
    fun s14() { for (m in Foo::class.java.declaredMethods) { m.invoke(Foo()) } }
    fun s15() { Foo::class.java.declaredFields.forEach { f -> f.isAccessible = true; f.get(null) } }
    fun s16() { Foo::class.java.declaredFields.map { it.name }.toList() }
    fun s17() { Proxy.newProxyInstance(javaClass.classLoader, arrayOf(Plugin::class.java)) { _, m, args -> m.invoke(this, *args) } }
    fun s18(m: Method) { m.declaringClass.getMethod("s18"); m.returnType.getMethod("s18b"); m.parameterTypes[0].getMethod("s18c") }
    fun s19(o: Any) { o.javaClass.superclass.getDeclaredField("s19"); o.javaClass.superclass!!.declaredFields }
    fun s20(o: Foo) { o.javaClass.superclass.getDeclaredField("s20") }
    fun s21() { Foo::class.java.enclosingClass.getMethod("s21"); Foo::class.java.componentType.getMethod("s21b") }
    fun s22() { Class.forName(OTHER); }
    fun s23() { Class.forName(OTHER_VAL) }
    fun s24() { Class.forName(OTHER_VAR) }
    fun s25() { Class.forName(OTHER_GET) }
    fun s26() { Class.forName(NN.N) }
    fun s27() { Class.forName(NN.V) }
    fun s28() { Class.forName(NN.F) }
    fun s29(h: Holder) { Class.forName(h.v) }
    fun s30() { Class.forName(Holder.C) }
    fun s31(h: Holder) { h.pub.getMethod("s31"); h.star.getMethod("s31b") }
    fun s32(c: Class<*>) { c.getMethod("s32"); c.declaredMethods; c.newInstance() }
    fun s33(o: Any) { when (o) { is Foo -> o.javaClass.getMethod("s33") } }
    fun s34(o: Any) { val f = o as? Foo ?: return; f.javaClass.getMethod("s34") }
    fun s35(o: Foo?) { o?.javaClass?.getMethod("s35") }
    fun s36() { val c: Class<Foo> = Foo::class.java; listOf("a").forEach { c.getMethod("s36").invoke(it) } }
    fun s37(name: String) { Foo::class.java.getMethod(name).invoke(null) }
    fun s38(name: String) { Foo::class.java.getMethod("get" + name).invoke(null) }
    fun s39(name: String) { Foo::class.java.getMethod("get$name") }
    fun s40() { Foo::class.java.getMethod("s40", *arrayOf(Int::class.java)).invoke(null) }
    fun s41() { val m = Foo::class.java.getMethod("s41"); val r = m.run { invoke(null) } }
    fun s42() { val m = Foo::class.java.getMethod("s42"); val r = with(m) { isAccessible = true; invoke(null) } }
    fun s43() { val m = Foo::class.java.getMethod("s43"); Thread { m.invoke(null) }.start() }
    fun s44() { val m = Foo::class.java.getMethod("s44"); Runnable { m.invoke(null) }.run() }
    fun s45(): Method { return Foo::class.java.getMethod("s45") }
    fun s46() { val x = s45(); x.invoke(null) }
    fun s47() { val p = Foo::class.java.getMethod("s47") to 1; p.first.invoke(null) }
    fun s48() { val l = listOf(Foo::class.java.getMethod("s48")); l[0].invoke(null); l.first().invoke(null) }
    fun s49() { val m = if (Build.VERSION.SDK_INT > 28) Foo::class.java.getMethod("s49") else Foo::class.java.getMethod("s49b"); m.invoke(null) }
    fun s50() { val m = Foo::class.java.getMethod("s50") ?: return; m.invoke(null) }
    fun s51() { val m: Method? = try { Foo::class.java.getMethod("s51") } catch (e: Exception) { null }; m?.invoke(null) }
    fun s52() { val m: Method?; try { m = Foo::class.java.getMethod("s52") } catch (e: Exception) { return }; m.invoke(null) }
    fun s53() { var m: Method? = null; m = Foo::class.java.getMethod("s53"); m.invoke(null); m = Foo::class.java.getMethod("s53b"); m.invoke(null) }
    fun s54() { val m = Foo::class.java.getMethod("s54"); val n = m; n.invoke(null) }
    fun s55() { val m = Foo::class.java.getMethod("s55") as Method; m.invoke(null) }
    fun s56() { val m = Foo::class.java.getMethod("s56"); fun g() = m.invoke(null); g() }
    fun s57() { val m = Foo::class.java.getMethod("s57"); m.getAnnotation(Deprecated::class.java); m.name.first() }
    fun s58() { Foo::class.java.getMethod("s58").parameterTypes.first().newInstance() }
    fun s59() { Foo::class.java.getMethod("s59").declaringClass.getConstructor().newInstance() }
    fun s60() { val m = requireNotNull(Foo::class.java.getMethod("s60")); m.invoke(null) }
    fun s61() { val m = checkNotNull(Foo::class.java.getMethod("s61")) { "x" }; m.invoke(null) }
    fun s62() { val m = Foo::class.java.getMethod("s62").takeIf { it.isAccessible }; m?.invoke(null) }
    fun s63() { val ms = Foo::class.java.methods; val m = ms.find { it.name == "s63" }; m?.invoke(null) }
    fun s64() { val ms = Foo::class.java.methods; val m = ms.find { "s64" == it.name }; m?.invoke(null) }
    fun s65() { val m = Foo::class.java.methods.first { m -> m.name == "s65" }; m.invoke(null); m.invoke(null) }
    fun s66(n: String) { val m = Foo::class.java.methods.first { it.name == n }; m.invoke(null) }
    fun s67() { val m = Foo::class.java.methods.asSequence().first { it.name == "s67" }; m.invoke(null) }
    fun s68() { val m = Foo::class.java.methods.single { it.name == "s68" && !it.isSynthetic }; m.invoke(null) }
    fun s69() { val m = Foo::class.java.methods.first { it.name.equals("s69") }; m.invoke(null) }
    fun s70() { val f = Foo::class.java.declaredFields.first { it.name == "s70" }; f.get(null) }
    fun s71() { val f = Foo::class.java.declaredFields.first { it.type == String::class.java }; f.get(null) }
    fun s72() { Foo::class.java.constructors.first { it.parameterCount == 0 }.newInstance() }
    fun s73() { Foo::class.java.methods[0].invoke(null) }
    fun s74() { Foo::class.java.methods.sortedBy { it.name }.first().invoke(null) }
    @UsesReflectionToConstruct(classConstant = Foo::class) fun s75() { Foo::class.java.getConstructor().newInstance() }
    @UsesReflectionToConstruct(className = "other.Foo", parameterTypes = []) fun s76() { Foo::class.java.getConstructor().newInstance() }
    @UsesReflectionToConstruct(className = "other.Foo", parameterTypes = [Int::class]) fun s77() { Foo::class.java.getConstructor().newInstance() }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "s78") fun s78() { Foo::class.java.getMethod("s78", String::class.java).invoke(null, "") }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "other") fun s79() { Foo::class.java.getMethod("s79", String::class.java).invoke(null, "") }
    @UsesReflectionToAccessMethod(classConstant = Foo::class, methodName = "s80", parameterTypes = [String::class]) fun s80() { Foo::class.java.getMethod("s80", String::class.java).invoke(null, "") }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "s81") fun s81() { Foo::class.java.getField("s81").get(null) }
    @UsesReflectionToAccessField(classConstant = Foo::class, fieldName = "zz") fun s82() { Foo::class.java.getField("s82").get(null) }
    @Suppress("ReflectionAnnotation", "ReflectionWithoutKeepAnnotations") fun s83() { Foo::class.java.getField("s83").get(null) }
}
class Kid : ParentCls() { fun k01() { base.getMethod("k01"); typed.getMethod("k01b") } }
abstract class Abs<T : Plugin> {
    abstract val type: Class<T>
    fun t01() = type.getDeclaredConstructor().newInstance()
    protected fun t02(): Class<*> = (javaClass.genericSuperclass as ParameterizedType).actualTypeArguments[0] as Class<*>
    fun t03() { t02().getMethod("t03") }
    fun t04() { (t02() as Class<Foo>).getMethod("t04") }
    @Suppress("UNCHECKED_CAST") fun t05(): T = ((javaClass.genericSuperclass as ParameterizedType).actualTypeArguments[0] as Class<T>).newInstance()
}
sealed interface Sl { companion object { fun of(n: String): Sl = Class.forName("real.Sl\$$n").kotlin.objectInstance as Sl } }
inline fun <reified T : Plugin> make(): T = T::class.java.getDeclaredConstructor().newInstance()
fun <T> makeAny(c: Class<T>): T = c.getDeclaredConstructor().newInstance()
fun <T : Plugin> makePlugin(c: Class<T>): T = c.getDeclaredConstructor().newInstance()
fun <T : Plugin> makePlugin2(c: Class<out T>, ctx: Context): T { val ctor = c.getDeclaredConstructor(Context::class.java); ctor.isAccessible = true; return ctor.newInstance(ctx) }
