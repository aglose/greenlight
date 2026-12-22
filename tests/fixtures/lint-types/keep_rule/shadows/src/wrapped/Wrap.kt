package wrapped

import java.lang.reflect.Method

open class Foo { fun x() {}; fun y() {}; companion object { fun c() {} } }
class Bar : Foo()
object Obj { fun o() {} }
class Wrapper(val javaClass: Class<*>)
class Wrapper2(val javaClass: Class<Foo>)
class Wrapper3 { val javaClass: Class<*> get() = Class.forName("a.b.W3") }
val Bar.javaClass: Class<out Foo> get() = Foo::class.java

class A1 {
    fun a01(w: Wrapper) { w.javaClass.getMethod("a01") }
    fun a02(w: Wrapper2) { w.javaClass.getMethod("a02") }
    fun a03(w: Wrapper3) { w.javaClass.getMethod("a03") }
    fun a04(w: Bar) { w.javaClass.getMethod("a04") }
    fun a05() { Foo.javaClass.getMethod("a05") }
    fun a06() { Obj.javaClass.getMethod("a06") }
    fun a07() { Foo.Companion.javaClass.getMethod("a07") }
    fun a08() { Foo.Companion::class.java.getMethod("a08") }
    fun a09(x: Any) { if (x is Foo) x.javaClass.getMethod("a09") }
    fun a10(x: Any) { if (x !is Foo) return; x.javaClass.getMethod("a10") }
    fun a11(x: Any) { when (x) { is Foo -> x.javaClass.getMethod("a11") } }
    fun a12(x: Foo) { if (x is Bar) x.javaClass.getMethod("a12") }
    fun a13(x: Foo?) { x!!; x.javaClass.getMethod("a13") }
    fun a14(x: Any) { (x as Foo).javaClass.getMethod("a14") }
    fun a15(x: Any?) { x as Foo; x.javaClass.getMethod("a15") }
    fun a16(x: Any?) { requireNotNull(x as? Foo).javaClass.getMethod("a16") }
    fun a17(x: Any?) { (x as? Foo)?.let { it.javaClass.getMethod("a17") } }
    fun a18(x: Any?) { (x as? Foo)?.run { javaClass.getMethod("a18") } }
    fun a19() { val javaClass = Class.forName("a.b.A19"); javaClass.getMethod("a19") }
    fun a20(javaClass: Class<Foo>) { javaClass.getMethod("a20") }
    fun a21(w: Wrapper) { with(w) { javaClass.getMethod("a21") } }
    fun a22(w: Wrapper?) { w?.javaClass?.getMethod("a22") }
    fun a23(l: List<Foo>) { l.first().javaClass.getMethod("a23") }
    fun a24(l: List<Foo>) { l.map { it.javaClass.getMethod("a24") } }
    fun a25(l: Array<Foo>) { l[0].javaClass.getMethod("a25") }
    fun a26(l: Map<String, Foo>) { l["x"]!!.javaClass.getMethod("a26"); l["x"]?.javaClass?.getMethod("a26b") }
    fun a27() { Foo().javaClass.getMethod("a27") }
    fun a28() { object : Foo() {}.javaClass.getMethod("a28") }
    fun a29(f: Foo) { f::class.java.getMethod("a29"); f::class.java }
    fun a30(x: Wrapper) { val c = x.javaClass; c.getMethod("a30") }
}
