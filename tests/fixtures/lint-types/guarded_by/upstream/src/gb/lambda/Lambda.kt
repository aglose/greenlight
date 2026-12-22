package gb.lambda

import com.google.errorprone.annotations.concurrent.GuardedBy

class Test {
  @GuardedBy("this")
  private var x: Int = 0

  fun m(nonInlined: (() -> Unit) -> Unit) {
    val r: () -> Unit = {
      x++
    }
    synchronized(this) {
      nonInlined {
        x++
      }
    }
  }
}
