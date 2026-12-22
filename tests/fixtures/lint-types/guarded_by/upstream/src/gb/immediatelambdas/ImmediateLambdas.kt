package gb.immediatelambdas

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.Optional

class Test {
  val x: Optional<Int> = Optional.empty()
  @GuardedBy("ys")
  private val ys: MutableList<Int> = mutableListOf()

  fun m() {
    x.ifPresent { y -> ys.add(y) }
    x.ifPresent(ys::add)
  }

  fun m2() {
    synchronized(ys) {
      x.ifPresent { y -> ys.add(y) }
      x.ifPresent(ys::add)
    }
  }
}
