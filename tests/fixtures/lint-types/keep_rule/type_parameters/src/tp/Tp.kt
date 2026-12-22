package tp

interface I
open class C
fun <T : I> a01(c: Class<out T>) { c.getMethod("a01") }
fun <T : C> a02(c: Class<out T>) { c.getMethod("a02") }
fun <T : I> a03(c: Class<out T>): T { return c.getDeclaredConstructor().newInstance() }
fun <T : C> a04(c: Class<out T>): T { return c.getDeclaredConstructor().newInstance() }
fun <T : I> a05(c: Class<out T>): T { val k = c.getDeclaredConstructor(); return k.newInstance() }
fun <T : C> a06(c: Class<out T>): T { val k = c.getDeclaredConstructor(); return k.newInstance() }
fun <T : I> a07(c: Class<T>): T { val k = c.getDeclaredConstructor(); return k.newInstance() }
fun <T : C> a08(c: Class<T>): T { val k = c.getDeclaredConstructor(); return k.newInstance() }
fun <T : I> a09(c: Class<T>, s: String): T { val d = c; return d.getDeclaredConstructor().newInstance() }
fun <T : I> a10(c: Class<T>?): T { return c!!.getDeclaredConstructor().newInstance() }
fun <T : I> a11(n: String): T { val c = Class.forName(n) as Class<T>; return c.getDeclaredConstructor().newInstance() }
fun <T : I> a12(n: String): T { return (Class.forName(n) as Class<T>).getDeclaredConstructor().newInstance() }
fun <T : I> a13(n: String): T { return Class.forName(n).getDeclaredConstructor().newInstance() as T }
fun <T : I> a14(n: String): T { val o = Class.forName(n).getDeclaredConstructor().newInstance(); return o as T }
fun <T : I> a15(c: Class<out T>, n: Int): T { val k = c.getDeclaredConstructor(String::class.java); return k.newInstance("x") }
fun <T : I> a16(c: Class<in T>) { c.getMethod("a16") }
fun <T : I> a17(n: String) = Class.forName(n) as Class<T>
fun <T : I> a18(n: String) = Class.forName(n) as Class<out T>
class K1<T : I> {
    fun b01(c: Class<T>) { c.getMethod("b01") }
    fun b02(c: Class<out T>) { c.getMethod("b02") }
    fun b03(c: Class<T>): T { val k = c.getDeclaredConstructor(); return k.newInstance() }
    fun <T : C> b04(c: Class<T>) { c.getMethod("b04") }
    inner class In { fun b05(c: Class<T>) { c.getMethod("b05") } }
    fun <R : T> b06(c: Class<R>) { c.getMethod("b06") }
    val b07 = { c: Class<T> -> c.getMethod("b07") }
    fun b08(n: String) = Class.forName(n) as Class<T>
    fun b09(n: String) = Class.forName(n).getConstructor().newInstance() as T
    companion object { fun <T : C> b10(c: Class<T>) { c.getMethod("b10") } }
    fun b11() { val c = Class.forName("x.y") as Class<T>; c.newInstance() }
    fun b12(c: Class<T>) { listOf(1).forEach { c.newInstance() } }
}
class K2<T : C> {
    fun d01(c: Class<T>) { c.getMethod("d01") }
    fun d02(c: Class<out T>) { c.getMethod("d02") }
    fun d03(c: Class<T>): T { val k = c.getDeclaredConstructor(); return k.newInstance() }
    fun d04(c: Class<out T>): T { val k = c.getDeclaredConstructor(); return k.newInstance() }
}
fun <T : I> e01(c: Class<T>) { fun g() { c.getMethod("e01") }; listOf(1).forEach { c.getMethod("e01b") } }
fun <T : I> List<Class<T>>.e02() { forEach { it.getMethod("e02") }; first().getMethod("e02b"); for (c in this) c.getMethod("e02c") }
fun <T : I> Class<T>.e03() { getMethod("e03"); this.getMethod("e03b") }
fun <T : List<String>> e04(c: Class<T>) { c.getMethod("e04") }
fun <T : Comparable<T>> e05(c: Class<T>) { c.getMethod("e05") }
fun <T : Enum<T>> e06(c: Class<T>) { c.getMethod("e06") }
fun <T : android.view.View> e07(c: Class<T>) { c.getConstructor().newInstance() }
fun <T : C?> e08(c: Class<T>) { c.getMethod("e08") }
suspend fun <T : I> e09(c: Class<T>) { c.getMethod("e09") }
fun <T : I> T.e10() { javaClass.getMethod("e10") }
fun <T : I> e11(o: T) { o.javaClass.getMethod("e11") }
fun <T> e12(o: T) { o!!.javaClass.getMethod("e12") }
