package b
import a.*
import c.m
import c.*
import d.*
import d.u
fun I.m() {}
fun I.t() {}
fun Obj.om() {}
fun use(i: I) {
  i.m()
  i.s()
  i.t()
  i.u()
  Comp.cm()
  Obj.om()
  a.Obj.om()
}
