package gb.methodreference_referencedmethodisflagged

import com.google.errorprone.annotations.concurrent.GuardedBy

class Test {
  @GuardedBy("this")
  fun guarded() {}

  fun m(rs: MutableList<() -> Unit>) {
    rs.add(this::guarded)
  }

  fun m2(rs: MutableList<() -> Unit>) {
    synchronized(this) {
      rs.add(this::guarded)
    }
  }
}
