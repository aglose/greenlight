package my.cool.lib
interface MyList {
  val magicCount: Int
  fun removeMiddle()
  fun get1(i: Int): String
}
open class Base { fun inherited(x: Int) {} }
class Impl : Base() { fun own(x: String) {} }
