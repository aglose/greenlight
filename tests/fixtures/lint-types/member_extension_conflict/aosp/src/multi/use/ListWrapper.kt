package multi.use

import multi.lib.MyList
import multi.own.removeMiddle // explicit

class ListWrapper(
  private val base: MyList
) : MyList by base

fun test(l : ListWrapper) {
  l.removeMiddle() // OK
}
