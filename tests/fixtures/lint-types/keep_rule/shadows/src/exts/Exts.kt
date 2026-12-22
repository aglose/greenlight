package exts

import java.lang.reflect.*

val Class<*>.methods: List<Method> get() = emptyList()
val Class<*>.simple: List<Method> get() = methods.toList()
fun Class<*>.getMethodz(n: String) = getMethod(n)
fun Class<*>.getField(n: Int) = getField(n.toString())
fun Array<Method>.first(f: (Method) -> Boolean): Method = this[0]
fun Array<Field>.find(f: (Field) -> Boolean): Field? = null
fun Method.invoke(x: String) = 1
fun <T> Constructor<T>.newInstance(x: Int, y: Int) = 1
infix fun Method.on(x: Any?) = invoke(x)
operator fun Field.getValue(t: Any?, p: Any?): Any? = get(t)
class Foo
class B1 {
    fun b01(c: Class<*>) { c.methods }
    fun b02(c: Class<*>) { c.getField(3) }
    fun b03(c: Class<*>) { c.declaredMethods.first { it.name == "b03" }.invoke(null) }
    fun b04(c: Class<*>) { c.declaredFields.find { it.name == "b04" }?.get(null) }
    fun b05(c: Class<Foo>) { c.getMethod("b05").invoke("x") }
    fun b06(c: Class<Foo>) { c.getConstructor().newInstance(1, 2) }
    fun b07(c: Class<Foo>) { c.getMethod("b07") on null }
    fun b08(c: Class<Foo>) { val x by c.getField("b08"); println(x) }
    fun b09(c: Class<Foo>) { c.getMethodz("b09") }
    private fun Class<*>.getDeclaredField(n: String, x: Int) = 1
    fun b10(c: Class<Foo>) { c.getDeclaredField("b10", 1); c.getDeclaredField("b10") }
    fun b11(c: Class<Foo>) { Class.forName("a.b.B11"); c.getMethodz("b11") }
    fun b12() { val Class = Kk(); Class.forName("a.b.B12") }
    class Kk { fun forName(s: String) = s }
}
