package d
import a.Lib
import a.Host
import c.ext as renamed
import c.other as oth
import e.other
import c.both
import e.both
import kotlin.collections.remove as extRemove
fun Lib.helper() { this.n("x") }
fun use(l: Lib, h: Host) {
  l.ext()
  l.renamed()
  l.other()
  l.oth()
  l.both("x")
  val set = mutableSetOf<String>()
  set.remove("hi")
  set.extRemove("hi")
  with(h) { this.n("q") }
  h.apply { l.n("r") }
}
