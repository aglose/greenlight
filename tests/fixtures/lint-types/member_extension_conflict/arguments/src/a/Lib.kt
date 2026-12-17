package a
interface L {
  fun x(a: Any)
  fun lit(i: Int)
  fun lit2(i: Long)
  fun dbl(d: Double)
  fun lam(f: () -> Unit)
  fun va(vararg s: String)
  fun dflt(a: Int = 0, b: String = "")
  fun nn(s: String)
}
class Box<T>(val v: T) { fun put(t: T) {}; fun <R> mapIt(f: (T) -> R): R = f(v) }
