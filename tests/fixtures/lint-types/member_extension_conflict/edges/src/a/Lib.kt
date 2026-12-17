package a
open class Open { open fun o() {} }
class Sub2 : Open() { override fun o() {} }
interface L {
  fun n(x: String)
  fun ov(a: Any)
  fun ov(a: String)
  fun d(x: Int, y: Int = 0)
  fun lam(f: (String) -> Unit)
  fun self(): L
  fun nul(x: String?)
  fun num(x: Number)
  fun lng(x: Long)
  fun two(a: Int, b: String)
}
class Wrap(val l: L) { fun get(): L = l }
enum class E { A; fun e() {} }
