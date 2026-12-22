package callee

class Foo
operator fun Any?.invoke(x: Int) = x
class U2 {
    fun a01() { Class.forName("a.b.A01")(1) }
    fun a02() { Foo::class.java.getMethod("a02")(1) }
    fun a03() { Foo::class.java.methods(1) }
    fun a04() { (Foo::class.java.getMethod("a04"))(1) }
    fun a05() { (Class.forName("a.b.A05"))(1) }
    fun a06() { Class.forName("a.b.A06")(1)(2)(3) }
    fun a07() { Foo::class.java.getMethod("a07")(1).toString() }
    fun a08() { Class.forName("a.b.A08"); Class.forName("a.b.A08b")(1).javaClass.getMethod("a08") }
    fun a09() { val m = Foo::class.java.getMethod("a09"); m(1) }
    fun a10() { val m = Foo::class.java.methods; m[0]; m[0](1) }
    fun a11() { Class.forName("a.b.A11"); Foo::class.java.getMethod("a11")(1) }
    fun a12() { Class.forName("a.b.A12"); val x = Foo::class.java.getMethod("a12")(1).hashCode() }
}
