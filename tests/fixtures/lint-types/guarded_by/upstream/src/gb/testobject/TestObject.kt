package gb.testobject

import com.google.errorprone.annotations.concurrent.GuardedBy

object TestObject {
  val lock = Any()

  @GuardedBy("lock") private var guardedInt = 0

  fun testGuardedIntInObject() {
    guardedInt == 1

    synchronized(lock) { guardedInt == 1 }
  }
}
