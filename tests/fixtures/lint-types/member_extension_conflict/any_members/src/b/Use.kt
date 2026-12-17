package b
import a.*
fun En.toString(): String = ""
fun En.hashCode(): Int = 0
fun En.equals(o: Any?): Boolean = false
fun D.toString(): String = ""
fun DT.toString(): String = ""
fun DT.hashCode(): Int = 0
fun D2.toString(): String = ""
fun D3.toString(): String = ""
fun D3.hashCode(): Int = 0
fun Leaf.toString(): String = ""
fun S.toString(): String = ""
fun Plain.toString(): String = ""
fun C.toString(): String = ""
fun MyList.toString(): String = ""
fun MyList.hashCode(): Int = 0
fun ArrayList<String>.toString(): String = ""
fun E1.toString(): String = ""
fun Iface.hashCode(): Int = 0
fun DI.hashCode(): Int = 0
fun WithComp.Companion.toString(): String = ""
fun use(e: En, d: D, dt: DT, d2: D2, d3: D3, leaf: Leaf, s: S, p: Plain, c: C, ml: MyList, al: ArrayList<String>, e1: E1, i: Iface, di: DI) {
  e.toString()
  e.hashCode()
  e.equals(e)
  En.A.toString()
  d.toString()
  dt.toString()
  dt.hashCode()
  d2.toString()
  d3.toString()
  d3.hashCode()
  leaf.toString()
  s.toString()
  p.toString()
  c.toString()
  ml.toString()
  ml.hashCode()
  al.toString()
  e1.toString()
  i.hashCode()
  di.hashCode()
  val di2: Iface = di
  di2.hashCode()
  WithComp.toString()
}
