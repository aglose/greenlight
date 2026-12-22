package gb.readwritelockunsupported

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.ReadWriteLock
import java.util.concurrent.locks.ReentrantReadWriteLock
import java.util.concurrent.locks.Lock

class ReentrantLockUnsupportedTest(
  val lock: ReadWriteLock,
  val reentrantLock: ReentrantReadWriteLock,
) {
  @GuardedBy("lock") private var guardedInt = 0

  @GuardedBy("reentrantLock") private var reentrantGuardedInt = 0

  fun testReadWriteLockIgnored() {
    guardedInt = 1
  }

  fun testReentrantLockIgnored() {
    reentrantGuardedInt = 1
  }
}
