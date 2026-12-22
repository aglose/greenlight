package other

const val OTHER = "a.b.Other"
val OTHER_VAL = "a.b.OtherVal"
var OTHER_VAR = "a.b.OtherVar"
val OTHER_GET get() = "a.b.OtherGet"
object Names { const val N = "a.b.N"; val V = "a.b.V"; @JvmField val F = "a.b.F" }
class Holder { val v = "a.b.HV"; companion object { const val C = "a.b.HC" }; private val clazz: Class<*> = Foo::class.java; val pub = Foo::class.java; val star: Class<*> = Foo::class.java }
class Foo { fun x() = 1 }
open class ParentCls { protected val base: Class<*> = Foo::class.java; protected val typed = Foo::class.java }
