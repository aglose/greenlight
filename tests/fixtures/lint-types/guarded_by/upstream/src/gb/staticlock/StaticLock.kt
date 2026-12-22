package gb.staticlock

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock

class StaticLockTest {
  companion object {
    val staticLock = Object()
  }

  @GuardedBy("StaticLockTest.class") private var guardedByClassInt = 0

  @GuardedBy("StaticLockTest.staticLock") private var guardedByFieldInt = 0

  // Error Prone's GuardedBy check does not resolve guard references referring to imported classes.
  // We follow its example.

  @GuardedBy("Lock.class") private var guardedByImportedClassInt = 0

  @GuardedBy("NonExistentClass.class") private var guardedByNonExistentClassInt = 0

  fun testStaticClassGuard() {
    guardedByClassInt = 1

    synchronized(StaticLockTest::class.java) { guardedByClassInt = 1 }

    synchronized(StaticLockTest::class) {
      guardedByClassInt = 1
    }
  }

  fun testStaticFieldGuard() {
    guardedByFieldInt = 1

    synchronized(StaticLockTest.staticLock) { guardedByFieldInt = 1 }

    synchronized(staticLock) { guardedByFieldInt = 1 }
  }
}
