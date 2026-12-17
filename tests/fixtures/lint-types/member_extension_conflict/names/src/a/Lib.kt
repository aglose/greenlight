package a
data class D(val x: Int)
class Outer {
  class Nested { fun nf() {} }
  inner class Inn { fun inf() {} }
  companion object Named { fun cf() {} }
}
enum class En { A, B; fun ef() {} }
object O { fun of() {} }
data object DO
@JvmInline value class V(val v: Int)
interface I
open class P { open fun m(x: Any) {} }
class Q : P() { fun m(x: String) {} }
