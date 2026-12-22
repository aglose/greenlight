package gb.methodlocks

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock

class MethodLocks {
  fun lockMethod(): Any = lock

  @GuardedBy("lockMethod()") private var guardedByFunInt = 0

  @GuardedBy("MethodLocks.staticLockMethod()") private var guardedByStaticFunInt = 0

  fun testGuardedByFunInt() {
    guardedByFunInt == 1

    synchronized(lockMethod()) { guardedByFunInt == 1 }

    synchronized(this.lockMethod()) { guardedByFunInt == 1 }
  }

  fun testGuardedByStaticFunInt() {
    guardedByStaticFunInt == 1

    synchronized(staticLockMethod()) { guardedByStaticFunInt == 1 }

    synchronized(MethodLocks.staticLockMethod()) { guardedByStaticFunInt == 1 }
  }

  companion object {
    val lock = Any()

    fun staticLockMethod(): Any = lock
  }
}
