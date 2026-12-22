package gb.inlinelambda

import com.google.errorprone.annotations.concurrent.GuardedBy

class Test {
  @GuardedBy("this")
  private var x: Int = 0

  fun m() {
    synchronized(this) {
      x.let { it + 1 }
      apply { x = 42 }
      run { x++ }
      also { x = 10 }
    }
  }
}
