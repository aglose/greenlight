package shadow

class Class<T> { fun getMethod(s: String): Any? = null; companion object { fun forName(s: String) = Class<Any>(); }; fun newInstance(): T? = null }
class Method { fun invoke(o: Any?) {} }
class Foo { fun getMethod(s: String): Method = Method(); val fields = 1; fun getDeclaredField(s: String) = 1; fun newInstance() = this }
val Foo.java get() = this
class Sh {
    fun a01() { Class.forName("a.b.A01") }
    fun a02() { Class.forName("a.b.A02").getMethod("a02") }
    fun a03() { Foo().getMethod("a03").invoke(null) }
    fun a04() { java.lang.Class.forName("a.b.A04") }
    fun a05() { java.lang.Class.forName("a.b.A05").getMethod("a05").invoke(null) }
    fun a06() { Foo().java.getMethod("a06") }
    fun a07() { Foo::class.java.getMethod("a07") }
    fun a08(c: Class<Foo>) { c.getMethod("a08"); c.newInstance() }
    fun a09(c: java.lang.Class<Foo>) { c.getMethod("a09"); c.newInstance() }
    fun a10() { val m = Foo::class.java.getMethod("a10"); run { val m = Foo().getMethod("z"); m.invoke(null) } }
}
