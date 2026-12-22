package gb.javautilconcurrentreadwritelock

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.ReadWriteLock
import java.util.concurrent.locks.Lock

class JavaUtilConcurrentReadWriteLockTest(val lock: ReadWriteLock) {
  @GuardedBy("lock") private var guardedInt = 0

  fun testReadWriteLockIgnored() {
    guardedInt = 1
  }
}
