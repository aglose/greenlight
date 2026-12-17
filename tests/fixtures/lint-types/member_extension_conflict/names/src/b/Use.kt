package b
import a.*
fun D.toString(): String = ""
fun D.hashCode(): Int = 0
fun D.equals(o: Any?): Boolean = false
fun D.copy(x: Int): D = this
fun D.component1(): Int = 0
fun Outer.Nested.nf() {}
fun Outer.Inn.inf() {}
fun Outer.Named.cf() {}
fun En.ef() {}
fun En.compareTo(o: En): Int = 0
fun O.of() {}
fun DO.toString(): String = ""
fun DO.hashCode(): Int = 0
fun V.toString(): String = ""
fun V.hashCode(): Int = 0
fun I.toString(): String = ""
fun Q.m(x: String) {}
fun Any.loc() {}
fun use(d: D, n: Outer.Nested, i: Outer.Inn, e: En, v: V, ii: I, q: Q) {
  d.toString()
  d.hashCode()
  d.equals(d)
  d.copy(1)
  d.component1()
  n.nf()
  i.inf()
  Outer.cf()
  Outer.Named.cf()
  a.Outer.cf()
  e.ef()
  En.A.ef()
  e.compareTo(En.B)
  O.of()
  a.O.of()
  DO.toString()
  DO.hashCode()
  v.toString()
  v.hashCode()
  ii.toString()
  q.m("s")
  class Loc { fun loc() {} }
  Loc().loc()
  val o = object { fun loc() {} }
  o.loc()
}
