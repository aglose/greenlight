package gen

import src.Foo
import kotlin.reflect.KClass

inline fun <reified T : Any> a01() { val c = T::class.java; c.getMethod("a01") }
inline fun <reified T : Foo> a02(): T = T::class.java.getDeclaredConstructor().newInstance()
fun <T : Any> a03(k: KClass<T>): T = k.java.newInstance()
fun <T : Foo> a04(k: KClass<T>): T = k.java.getConstructor().newInstance()
fun <T> a05(c: Class<T>, vararg a: Any): T = c.getConstructor().newInstance(*a)
fun <T : Runnable> a06(c: Class<T>): T = c.getConstructor().newInstance()
fun <T : List<Foo>> a07(c: Class<T>): T = c.getConstructor().newInstance()
fun <T : Comparable<T>> a08(c: Class<T>) { c.getMethod("a08") }
fun <T : Foo, U : T> a09(c: Class<U>) { c.getMethod("a09") }
fun <T : Enum<T>> a10(c: Class<T>) { c.getMethod("a10") }
interface Fac { fun <T : Foo> create(c: Class<T>): T }
class F2 : Fac { override fun <T : Foo> create(c: Class<T>): T { return c.getConstructor(String::class.java).newInstance("x") as T } }
class F3 : Fac { override fun <T : Foo> create(c: Class<T>): T { if (c.isAssignableFrom(Foo::class.java)) { return c.getConstructor().newInstance() }; throw IllegalArgumentException() } }
abstract class Base<T : Foo> { abstract val clazz: Class<T>; fun mk(): T = clazz.newInstance(); fun mk2() = clazz.getConstructor().newInstance() }
class Impl : Base<Foo>() { override val clazz = Foo::class.java; fun f() { clazz.getMethod("impl") } }
class Hold<T : Any>(val k: KClass<T>) { fun f() { k.java.getMethod("hold") }; val c = k.java; fun g() { c.getMethod("holdc") } }
fun <T> T.ext() where T : Foo { this.javaClass.getMethod("ext") }
fun <T : Foo> T.ext2() { javaClass.getMethod("ext2") }
fun Foo.ext3() { javaClass.getMethod("ext3") }
fun Any.ext4() { javaClass.getMethod("ext4") }
fun Any?.ext5() { this?.javaClass?.getMethod("ext5") }
fun Class<*>.ext6() { newInstance() }
fun Class<*>.ext7() = declaredFields
fun <T> Class<T>.ext8() = newInstance()
fun Class<Foo>.ext9() = getConstructor().newInstance()
fun <T : Foo> Class<T>.ext10() = getConstructor().newInstance()
fun Class<out Foo>.ext11() = getMethod("ext11")
val Class<*>.ext12 get() = getMethod("ext12")
val <T> Class<T>.ext13: T get() = newInstance()
fun java.lang.reflect.ParameterizedType.ext14() { (rawType as Class<*>).getMethod("ext14") }
class VB { fun f(): Any { val t = javaClass.genericSuperclass as java.lang.reflect.ParameterizedType; val c = t.actualTypeArguments[0] as Class<Foo>; return c.getMethod("inflate", String::class.java).invoke(null, "x") as Foo } }
class VB2<T> { fun f(): T { val t = javaClass.genericSuperclass as java.lang.reflect.ParameterizedType; val c = t.actualTypeArguments[0] as Class<T>; return c.getMethod("inflate", String::class.java).invoke(null, "x") as T } }
