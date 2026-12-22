package cast

import android.app.Activity
import android.content.Context
import android.view.View
import java.lang.reflect.*

interface Plugin { fun go() }
interface Fac<T> { fun make(): T }
abstract class Base { open fun x() {} }
class Impl : Base(), Plugin { override fun go() {} }
typealias PlugA = Plugin
object Ld {
    fun a01(n: String) = Class.forName(n).newInstance() as Plugin
    fun a02(n: String) = Class.forName(n).newInstance() as? Plugin
    fun a03(n: String): Plugin = Class.forName(n).getDeclaredConstructor().newInstance() as Plugin
    fun a04(n: String) = (Class.forName(n) as Class<Plugin>).newInstance()
    fun a05(n: String) = (Class.forName(n) as Class<out Plugin>).getDeclaredConstructor().newInstance()
    fun a06(n: String) = Class.forName(n).asSubclass(Plugin::class.java).newInstance()
    fun a07(n: String) = Class.forName(n).asSubclass(Plugin::class.java).getDeclaredConstructor().newInstance()
    fun a08(n: String) { val c = Class.forName(n); val p = c.newInstance() as Plugin; p.go() }
    fun a09(n: String) { val c = Class.forName(n) as Class<Plugin>; val p = c.newInstance(); p.go() }
    fun a10(n: String) { val c: Class<out Plugin> = Class.forName(n) as Class<out Plugin>; c.getConstructor().newInstance() }
    fun a11(n: String) { val o = Class.forName(n).newInstance(); if (o is Plugin) o.go() }
    fun a12(n: String) { val o = Class.forName(n).newInstance(); (o as Plugin).go() }
    fun a13(n: String) { (Class.forName(n).newInstance() as Plugin).go() }
    fun a14(n: String) { ((Class.forName(n).getConstructor().newInstance()) as Plugin).go() }
    fun a15(n: String) = Class.forName(n).newInstance() as PlugA
    fun a16(n: String) = Class.forName(n).newInstance() as Fac<String>
    fun a17(n: String) = Class.forName(n).newInstance() as Fac<*>?
    fun a18(n: String) = Class.forName(n).newInstance() as List<Plugin>
    fun a19(n: String) = Class.forName(n).newInstance() as Any
    fun a20(n: String) = Class.forName(n).newInstance() as String
    fun <T> a21(n: String) = Class.forName(n).newInstance() as T
    fun <T : Plugin> a22(n: String) = Class.forName(n).newInstance() as T
    inline fun <reified T : Base> a23(n: String) = Class.forName(n).newInstance() as T
    fun a24(n: String) = Class.forName(n).getConstructor(Context::class.java).newInstance(null) as View
    fun a25(n: String, c: Context) = Class.forName(n, false, c.classLoader).asSubclass(View::class.java).getConstructor(Context::class.java).newInstance(c)
    fun a26(n: String) = Class.forName(n).kotlin.objectInstance as Plugin
    fun a27(n: String) = Class.forName(n).getField("INSTANCE").get(null) as Plugin
    fun a28(n: String) = Class.forName(n).getDeclaredField("INSTANCE").get(null) as? Plugin
    fun a29(n: String) = Class.forName(n).getMethod("getInstance").invoke(null) as Plugin
    fun a30(n: String) = Class.forName(n).getMethod("a30").invoke(null) as Function0<Unit>
    fun a31(n: String) = Class.forName(n).getMethod("a31").invoke(null) as () -> Unit
    fun a32(n: String) = Class.forName(n).getMethod("a32").invoke(null) as Array<String>
    fun a33(n: String) = Class.forName(n).getMethod("a33").invoke(null) as IntArray
    fun a34(n: String) = Class.forName(n) as Class<*>
    fun a35(n: String) = Class.forName(n) as Class<Activity>
    fun a36(n: String) = Class.forName(n) as? Class<out Activity> ?: Activity::class.java
    fun a37(n: String): Class<out Plugin> = Class.forName(n) as Class<out Plugin>
    fun a38(n: String) = Class.forName(n) as Class<in Plugin>
    fun a39(n: String) = Class.forName(n) as Class<Fac<String>>
    fun <T : Plugin> a40(n: String) = Class.forName(n) as Class<T>
    fun a41(n: String) = Class.forName(n).asSubclass(PlugA::class.java)
    fun a42(n: String, k: Class<out Plugin>) = Class.forName(n).asSubclass(k)
    fun a43(n: String) = try { Class.forName(n) as Class<Plugin> } catch (e: Exception) { null }
    fun a44(n: String) = Plugin::class.java.isAssignableFrom(Class.forName(n))
    fun a45(n: String) = Class.forName(n).let { it as Class<Plugin> }
    fun a46(n: String) = Class.forName(n).let { it.newInstance() as Plugin }
    fun a47(n: String) = Class.forName(n)!!.newInstance()!! as Plugin
    fun a48(n: String) = listOf(Class.forName(n).newInstance() as Plugin, Class.forName(n).newInstance())
    fun a49(n: String) = println(Class.forName(n).newInstance() as Plugin)
    fun a50(n: String) = foo(Class.forName(n).newInstance()) as Plugin
    fun foo(a: Any) = a
    fun a51(n: String) = Class.forName(n + "Impl").newInstance() as Plugin
    fun a52(n: String) = Class.forName("cast.Impl").newInstance() as Plugin
    fun a53() = Class.forName("cast.Impl") as Class<Plugin>
    fun a54() = Class.forName("cast.Impl").asSubclass(Plugin::class.java).newInstance()
    fun a55(n: String) = if (n == "") null else Class.forName(n).newInstance() as Plugin
    fun a56(n: String): Any { return Class.forName(n).newInstance() as Plugin }
    fun a57(n: String) = Class.forName(n).newInstance().apply { hashCode() } as Plugin
    fun a58(n: String) = Class.forName(n).run { newInstance() } as Plugin
    fun a59(n: String) = Class.forName(n).newInstance() is Plugin
    fun a60(n: String) = "" + Class.forName(n) as Any
    fun a61(n: String) = Class.forName(n.toString() as String).newInstance()
}
