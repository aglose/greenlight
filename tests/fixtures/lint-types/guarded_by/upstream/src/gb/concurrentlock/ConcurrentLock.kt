package gb.concurrentlock

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock
import kotlin.concurrent.withLock

class ConcurrentLockTestClass(private val lock: Lock) {
  @GuardedBy("lock") private var guardedInt = 0

  @GuardedBy("lock") private fun guardedFun() {}

  fun testLock() {
    guardedInt = 1

    lock.lock()
    try {
      guardedInt = 1
      guardedInt == 1
    } finally {
      lock.unlock()
    }

    guardedInt = 1
  }

  fun testLockImproperUnlock() {
    lock.lock()
    try {
      // thrown. Try using withLock() or a try/finally expression
      guardedInt = 1
    } finally {}

    lock.unlock()
  }

  fun testUnlockInCatchAndFinally() {
    lock.lock()
    try {
      guardedInt = 1
    } catch (e: Exception) {
      lock.unlock()
    } finally {
      lock.unlock()
    }
  }

  fun testUnlockInCatch() {
    lock.lock()
    try {
      // thrown. Try using withLock() or a try/finally expression
      guardedInt = 1
    } catch (e: Exception) {
      lock.unlock()
    }
  }

  fun testWithLock() {
    guardedInt = 1

    lock.withLock {
      guardedInt = 1
      guardedInt == 1
    }

    guardedInt = 1
  }

  fun testThisQualifiedWithLock() {
    lock.withLock { this.guardedInt = 1 }
  }

  fun ConcurrentLockTestClass.testRedundantExtensionFunction() {
    this@ConcurrentLockTestClass.lock.lock()
    try {
      this@testRedundantExtensionFunction.guardedInt = 1

      this.guardedInt = 1

      guardedInt = 1

      this@ConcurrentLockTestClass.guardedInt = 1
    } finally {
      this@ConcurrentLockTestClass.lock.unlock()
    }

    this@testRedundantExtensionFunction.lock.lock()
    try {
      this@ConcurrentLockTestClass.guardedInt = 1

      this@testRedundantExtensionFunction.guardedInt = 1

      this.guardedInt = 1
    } finally {
      this@testRedundantExtensionFunction.lock.unlock()
    }

    this@ConcurrentLockTestClass.lock.withLock {
      this@testRedundantExtensionFunction.guardedInt = 1

      this@ConcurrentLockTestClass.guardedInt = 1
    }
  }

  fun testWithLockWithMethodRef() {
    // TODO(b/179261580): Support some known-safe uses of function references
    lock.withLock(::guardedFun)
  }
}
