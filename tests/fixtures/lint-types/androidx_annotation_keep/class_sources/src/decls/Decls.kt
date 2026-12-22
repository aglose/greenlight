package decls

open class Foo
open class Bar : Foo()
class A(val c: Class<out Foo> = Bar::class.java, var v: Class<Foo>? = null, val n: Class<out Foo>) {
    val pub: Class<out Foo> = Bar::class.java
    @JvmField val jf: Class<out Foo> = Bar::class.java
    @JvmField var jv: Class<Foo>? = null
    lateinit var late: Class<Foo>
    val g: Class<out Foo> get() = Bar::class.java
    val l: Class<out Foo> by lazy { Bar::class.java }
    var pv: Class<Foo>? = null
    companion object { val cp: Class<out Foo> = Bar::class.java; @JvmField val cj: Class<out Foo> = Bar::class.java; @JvmStatic val cs: Class<out Foo> = Bar::class.java }
}
open class Sup(protected val sc: Class<out Foo> = Bar::class.java) { protected val sp: Class<out Foo> = Bar::class.java; @JvmField protected val sj: Class<out Foo> = Bar::class.java; protected var sv: Class<Foo>? = null }
object O { val op: Class<out Foo> = Bar::class.java; @JvmField val oj: Class<out Foo> = Bar::class.java; lateinit var ol: Class<Foo> }
val top: Class<out Foo> = Bar::class.java
var topv: Class<Foo>? = null
@JvmField val topj: Class<out Foo> = Bar::class.java
lateinit var topl: Class<Foo>
interface HasC { val hc: Class<out Foo> }
enum class E(val c: Class<out Foo>) { X(Bar::class.java), Y(Foo::class.java) }
enum class E2(val c: Class<out Foo> = Bar::class.java) { X; fun f() { c.getMethod("e2") } }
