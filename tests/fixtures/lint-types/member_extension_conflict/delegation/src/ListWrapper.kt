import my.cool.lib.*
import users.own.magicCount
import users.own.removeMiddle
import users.own.inherited
import users.own.own
import users.own.get1

class ListWrapper(private val base: MyList) : MyList by base

fun test(l: ListWrapper, m: MyList, i: Impl) {
  val x = l.magicCount
  l.removeMiddle()
  m.removeMiddle()
  val y = m.magicCount
  m.get1(1)
  m.get1(1L)
  i.inherited(3)
  i.own("a")
  i.own(3)
}
