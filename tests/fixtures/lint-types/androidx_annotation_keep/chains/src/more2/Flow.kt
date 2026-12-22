package more2

import java.lang.reflect.Constructor
import java.lang.reflect.Field
import java.lang.reflect.Method
import kotlin.reflect.KClass

class Foo
class Flow {
    private val d01 by lazy { Foo::class.java.getDeclaredMethod("d01").apply { isAccessible = true } }
    private val d02: Method? by lazy { runCatching { Foo::class.java.getDeclaredMethod("d02") }.getOrNull() }
    private val d03 = try { Foo::class.java.getDeclaredField("d03") } catch (e: Exception) { null }
    fun d04() { val m by lazy { Foo::class.java.getDeclaredMethod("d04") }; m.invoke(null) }
    fun d05() { runCatching { Foo::class.java.getDeclaredMethod("d05").invoke(null) } }
    fun d06() { runCatching { Foo::class.java.getDeclaredMethod("d06") }.onSuccess { it.invoke(null) } }
    fun d07() = runCatching { Class.forName("a.b.D07").getMethod("d07").invoke(null) as String }.getOrDefault("")
    fun d08() { val c: Constructor<*> = Foo::class.java.getConstructor(); c.isAccessible = true; c.newInstance() }
    fun d09() { val f: Field = Foo::class.java.getDeclaredField("d09"); f.isAccessible = true; f.get(null) }
    fun d10() { val f = Foo::class.java.getDeclaredField("d10").also { it.isAccessible = true }; f[null] }
    fun d11(cb: (String) -> Unit) { val m = Foo::class.java.getMethod("d11"); cb(m.name) }
    fun d12(map: Map<String, Any>) { val m = Foo::class.java.getMethod("d12"); map.get("x"); map["y"] }
    fun d13() { val m = Foo::class.java.getMethod("d13"); use(m) }
    fun use(m: Method) { m.invoke(null) }
    fun d14() { val m = synchronized(this) { Foo::class.java.getMethod("d14") }; m.invoke(null) }
    fun d15() { val m = Foo::class.java.getMethod("d15"); val o = m.invoke(null); val p = m.invoke(null, o) }
    fun d16(n: String) { val o = Class.forName(n).getConstructor(String::class.java).newInstance("x"); o.toString() }
    fun d17(n: String) = try { Class.forName(n).getConstructor().newInstance() } catch (e: Exception) { null }
    fun d18(n: String) = Class.forName(n).getConstructor().newInstance()?.let { it as Foo }
    fun d19(k: Class<out Foo>) = k.getConstructor().newInstance().also { it.toString() }
    fun d20(k: Class<out Foo>): Foo { return k.constructors[0].newInstance() as Foo }
    fun d21(k: Class<out Foo>): Foo { return k.constructors.single().newInstance() as Foo }
    fun d22(k: Class<Foo>) { val c = k.declaredConstructors.first(); c.newInstance() }
}
