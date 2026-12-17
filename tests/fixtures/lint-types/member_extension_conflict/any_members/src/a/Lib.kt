package a
enum class En { A }
data class D(val x: Int)
data class DT(val x: Int) { override fun toString() = "" }
open class Base { override fun toString() = "" }
data class D2(val x: Int) : Base()
open class FinalBase { final override fun toString() = "" }
data class D3(val x: Int) : FinalBase()
sealed class S
data class Leaf(val x: Int) : S()
class Plain
open class B { override fun toString() = "" }
class C : B()
class MyList : ArrayList<String>()
class E1 : Exception()
interface Iface
data class DI(val x: Int) : Iface
annotation class Ann
class WithComp { companion object }
