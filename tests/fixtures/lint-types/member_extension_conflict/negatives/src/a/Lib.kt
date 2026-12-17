package a
interface L {
  fun amb(a: CharSequence)
  fun amb(a: Comparable<String>)
  fun dflt(a: String)
  fun dflt(a: String, b: Int = 0)
  fun sus(a: String)
  suspend fun sus2(a: String)
  fun ta(a: String)
  fun inObj(a: String)
  fun loc(a: String)
  fun lst(): List<L>
}
class Box<T>(val v: T) { fun size2(): Int = 0; fun put(t: T) {} }
typealias LL = L
object Holder {
  fun L.inObj(a: String) {}
}
