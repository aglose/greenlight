package more2

import java.lang.reflect.Constructor
import java.lang.reflect.Field
import java.lang.reflect.Method
import kotlin.reflect.KClass

class Foo
open class Gen<T>
class Two<A, B>
open class Base

class Self : Base() {
    fun a01() { javaClass.getMethod("a01") }
    fun a02() { val c = javaClass; c.getMethod("a02") }
    fun a03() { this.javaClass.getMethod("a03") }
    fun a04() { this::class.java.getMethod("a04") }
    fun a05() { listOf(1).forEach { javaClass.getMethod("a05") } }
    fun a06(f: Foo) { f.apply { javaClass.getMethod("a06") } }
    fun a07(f: Foo) { with(f) { this@Self.javaClass.getMethod("a07") } }
    fun a08() { object : Runnable { override fun run() { javaClass.getMethod("a08") } } }
    fun a09() { javaClass.declaredFields }
    fun a10() { javaClass.getDeclaredConstructor().newInstance() }
    fun a11() { val m = javaClass.getDeclaredMethod("a11"); m.invoke(this) }
    fun a12() { javaClass.newInstance() }
    fun a13() { (javaClass).getMethod("a13") }
    fun a14() { javaClass?.getMethod("a14") }
    val a15 = javaClass.getMethod("a15")
    init { javaClass.getMethod("a16") }
    companion object { fun a17() { javaClass.getMethod("a17") } }
    class Nested { fun a18() { javaClass.getMethod("a18") } }
    inner class In { fun a19() { javaClass.getMethod("a19"); this@Self::class.java.getMethod("a19b") } }
    fun Foo.a20() { javaClass.getMethod("a20") }
    fun Any.a21() { javaClass.getMethod("a21") }
    fun a22() { this::class.java.newInstance() }
}
object Obj { fun b01() { javaClass.getMethod("b01"); Obj::class.java.getMethod("b01b"); Obj.javaClass.getMethod("b01c") } }
enum class En { A; fun b02() { javaClass.getMethod("b02"); A::class.java.getMethod("b02b"); En::class.java.getMethod("b02c") } }
interface If { fun b03() { javaClass.getMethod("b03") } }
class G<T> { fun b04() { javaClass.getMethod("b04"); this::class.java.getMethod("b04b"); G::class.java.getMethod("b04c") } }
fun Foo.b05() { javaClass.getMethod("b05") }
fun Any.b06() { javaClass.getMethod("b06") }
fun String.b07() { javaClass.getMethod("b07") }
fun <T : Any> T.b08() { javaClass.getMethod("b08") }
fun <T : Foo> T.b09() { javaClass.getMethod("b09") }
fun Foo?.b10() { this!!.javaClass.getMethod("b10") }
fun Gen<String>.b11() { javaClass.getMethod("b11") }
