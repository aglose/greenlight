package gb.thisqualified

import com.google.errorprone.annotations.concurrent.GuardedBy

class ThisQualifiedTestClass {
  @GuardedBy("this") private var state = ""

  fun updateState(state: String) {
    this.state = state
    synchronized(this) { this.state = state }
  }
}
