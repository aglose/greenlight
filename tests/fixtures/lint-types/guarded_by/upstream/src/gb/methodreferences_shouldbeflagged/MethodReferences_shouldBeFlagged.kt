package gb.methodreferences_shouldbeflagged

import com.google.errorprone.annotations.concurrent.GuardedBy

class Test {
  @GuardedBy("this")
  private val xs: MutableList<Int> = mutableListOf()

  fun m(preds: MutableList<(Int) -> Boolean>) {
    preds.add(xs::contains)
  }

  fun m2(preds: MutableList<(Int) -> Boolean>) {
    synchronized(this) {
      preds.add(xs::contains)
    }
  }
}
