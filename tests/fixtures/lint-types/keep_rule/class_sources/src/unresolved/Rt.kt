package unresolved
import java.io.Serializable
interface H<T> { fun f() }
class R<T> : H<T> { override fun f() {} }
class Good
interface Plain
class Rt {
    fun a01(k: Class<out H<Good>>?): Any { val r = k?.getDeclaredConstructor()?.also { it.isAccessible = true }?.newInstance() ?: R(); return r }
    fun a02(k: Class<out H<Bad>>?): Any { val r = k?.getDeclaredConstructor()?.also { it.isAccessible = true }?.newInstance() ?: R<Bad>(); return r }
    fun a03(k: Class<out H<Bad>>) { k.getDeclaredConstructor().newInstance() }
    fun a04(k: Class<H<Bad>>) { k.getDeclaredConstructor().newInstance() }
    fun a05(k: Class<out Bad>) { k.getDeclaredConstructor().newInstance() }
    fun a06(k: Class<Bad>) { k.getDeclaredConstructor().newInstance() }
    fun a07(k: Class<out Plain>?) { k?.getDeclaredConstructor()?.newInstance() }
    fun a08(k: Class<out H<Good>>?) { k?.getDeclaredConstructor()?.newInstance() }
    fun a09(k: Class<out H<List<Bad>>>) { k.getMethod("a09").invoke(null) }
    fun a10(k: Class<out H<Good>>?) { k?.getDeclaredConstructor()?.also { it.isAccessible = true }?.newInstance() }
    fun a11(k: Class<out H<Good>>) { k.getDeclaredConstructor().also { it.isAccessible = true }.newInstance() }
    fun a12(k: Class<out H<*>>) { k.getDeclaredConstructor().newInstance() }
    fun a13(k: Class<out H<Good>>) { k.newInstance() }
    fun a14(k: Class<out H<Bad>>) { k.newInstance() }
    fun a15(k: Class<out H<Good>>?) { k?.newInstance() ?: R() }
    fun a16(k: Class<out H<Bad>>?) { val x = k?.newInstance() ?: R() }
    fun a17() { val x = R<Bad>(); x.javaClass.getMethod("a17") }
    fun a18(x: H<Bad>) { x.javaClass.getMethod("a18"); x::class.java.getMethod("a18b") }
    fun a19(n: String) { Class.forName(n) as Class<H<Bad>> }
    fun a20(n: String) { Class.forName(n).newInstance() as H<Bad> }
    fun a21(n: String) { Class.forName(n).newInstance() as Bad }
    fun a22(n: String) { Class.forName(n) as Class<Bad> }
    fun a23() { Bad::class.java.getMethod("a23") }
    fun a24(x: Bad) { x.javaClass.getMethod("a24") }
    fun a25(k: Class<H<Good>>) { k.getMethod("a25"); k.newInstance() }
    fun a26(l: List<Bad>) { Good::class.java.getMethod("a26").invoke(l) }
}
class Rt2(private val k: Class<out H<Good>>?, val k2: Class<out H<Bad>>) { fun b01() { k?.getMethod("b01") }; fun b02() { k2.getMethod("b02") } }
private class Rt3(private val h: Class<out H<Good>>?) : Serializable { fun c01() { make(h) } }
private fun make(h: Class<out H<Good>>?) = h?.getDeclaredConstructor()?.also { it.isAccessible = true }?.newInstance() ?: R()
private fun make2(h: Class<out H<Good>>? = null) = h?.getDeclaredConstructor()?.newInstance()
private fun make3(h: Class<out H<Good>>?) { val h = h?.getDeclaredConstructor()?.newInstance() }
