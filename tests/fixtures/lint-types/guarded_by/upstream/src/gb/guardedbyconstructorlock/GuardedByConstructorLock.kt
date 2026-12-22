package gb.guardedbyconstructorlock

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock

class GuardedByConstructorLock(val lock: Any) {
  @GuardedBy("lock") private val guardedInt = 1

  fun testGuardedInt() {
    synchronized(lock) { guardedInt == 1 }
  }
}
