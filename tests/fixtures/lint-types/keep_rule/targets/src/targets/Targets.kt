package targets

import kotlin.lazy

val top = Class.forName("a.b.Top")
val topGetter get() = Class.forName("a.b.TopGetter")
val topLazy by lazy { Class.forName("a.b.TopLazy") }
var topAccessors: Class<*>? = Class.forName("a.b.TopInit")
    get() = Class.forName("a.b.TopGet")
    set(v) { field = Class.forName("a.b.TopSet") }
fun topFun() = Class.forName("a.b.TopFun")
fun topDefault(c: Class<*> = Class.forName("a.b.TopDefault")) {}

open class Base(c: Class<*>?)

class Targets(c: Class<*> = Class.forName("a.b.CtorDefault"), val p: Class<*> = Class.forName("a.b.CtorPropDefault")) : Base(Class.forName("a.b.SuperArg")) {
    val prop = Class.forName("a.b.Prop")
    val lambda = { Class.forName("a.b.Lambda") }
    val byLazy by lazy { Class.forName("a.b.ByLazy") }
    val byLazyBlock: Class<*> by lazy(LazyThreadSafetyMode.NONE) {
        val x = Class.forName("a.b.ByLazyBlock")
        x
    }
    val obj = object : Runnable {
        val inObj = Class.forName("a.b.InObj")
        override fun run() { Class.forName("a.b.InObjRun") }
    }
    init { Class.forName("a.b.Init") }
    init { Class.forName("a.b.Init2") }
    constructor(i: Int) : this(Class.forName("a.b.Delegation")) { Class.forName("a.b.Secondary") }
    fun localFun() {
        fun inner() = Class.forName("a.b.LocalFun")
        val l = { Class.forName("a.b.LocalLambda") }
        class LocalClass { fun f() = Class.forName("a.b.LocalClassFun"); val g = Class.forName("a.b.LocalClassProp") }
        object : Runnable { override fun run() { Class.forName("a.b.LocalObj") } }
    }
    companion object {
        val inCompanion = Class.forName("a.b.InCompanion")
        @JvmField val inCompanionField = Class.forName("a.b.InCompanionField")
        @JvmStatic fun inCompanionStatic() = Class.forName("a.b.InCompanionStatic")
        init { Class.forName("a.b.CompanionInit") }
    }
    inner class Inner { val i = Class.forName("a.b.Inner") }
}
object Obj {
    val o = Class.forName("a.b.ObjProp")
    fun f() = Class.forName("a.b.ObjFun")
    init { Class.forName("a.b.ObjInit") }
}
enum class En(c: Class<*>) { A(Class.forName("a.b.EnumArg")), B(String::class.java) { val x = Class.forName("a.b.EnumBody") } }
interface Iface { fun f() = Class.forName("a.b.IfaceFun"); val p get() = Class.forName("a.b.IfaceProp") }
data class Dat(val c: Class<*> = Class.forName("a.b.DataDefault")) {
    fun ext() = Unit
}
fun String.ext() = Class.forName("a.b.Ext")
suspend fun susp() = Class.forName("a.b.Suspend")
inline fun <reified T> inl() = Class.forName("a.b.Inline")
class Delegated : Lazy<Class<*>> by lazy({ Class.forName("a.b.ClassDelegate") })
