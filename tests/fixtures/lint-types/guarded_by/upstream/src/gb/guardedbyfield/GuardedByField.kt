package gb.guardedbyfield

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock

open class GuardedByFieldTestSuper {
  val superLock = Object()
}

class GuardedByFieldTest() : GuardedByFieldTestSuper() {
  val lock = Object()
  var nonFinalLock = Object()

  @GuardedBy("lock") @get:GuardedBy("lock") @set:GuardedBy("lock") var guardedInt: Int = 0

  @GuardedBy("superLock") private var superGuardedInt: Int = 0

  @GuardedBy("nonFinalLock") private var notProperlyGuardedInt = 0

  fun testNoLock() {
    guardedInt = 1
    guardedInt == 1
  }

  fun testNoSuperLock() {
    superGuardedInt = 1
    superGuardedInt == 1
  }

  fun testSyncBlock() {
    synchronized(lock) {
      guardedInt = 1
      guardedInt == 1
      this.guardedInt = 1
      this.guardedInt == 1
    }

    synchronized(this.lock) {
      guardedInt = 1
      guardedInt == 1
    }

    synchronized(superLock) {
      superGuardedInt = 1
      superGuardedInt == 1
    }
  }

  fun testOtherInstance(other: GuardedByFieldTest) {
    synchronized(lock) {
      other.guardedInt == 1
      other.guardedInt.inc()

      guardedInt == 1
      guardedInt.inc()
    }

    synchronized(other.lock) {
      guardedInt == 1

      other.guardedInt == 1
      other.guardedInt.inc()
    }
  }

  inner class Inner {
    @GuardedBy("lock") @set:GuardedBy("lock") @get:GuardedBy("lock") var innerGuardedInt: Int = 0

    fun testNoLock() {
      innerGuardedInt = 1
      innerGuardedInt == 1
    }

    fun testLock() {
      synchronized(lock) {
        innerGuardedInt = 1
        innerGuardedInt == 1
      }
    }
  }

  inner class InnerShadowed {
    val superLock = Object()

    @GuardedBy("superLock") private var shadowedGuardedInt: Int = 0

    fun testShadowedLock() {
      synchronized(superLock) {
        shadowedGuardedInt = 1
        shadowedGuardedInt == 1
      }
    }

    fun testWrongShadowedLock() {
      shadowedGuardedInt = 1
      shadowedGuardedInt == 1
    }
  }

  inner class InnerGuardedByFieldTest : GuardedByFieldTestSuper() {
    @GuardedBy("superLock") private var shadowedGuardedInt: Int = 0

    fun testShadowedLock() {
      synchronized(superLock) {
        shadowedGuardedInt = 1
        shadowedGuardedInt == 1
      }
    }

    fun testWrongShadowedLock() {
      shadowedGuardedInt = 1
      shadowedGuardedInt == 1
    }
  }

  class Nested(@GuardedBy("blah") private var constructorInt: Int) {
    @GuardedBy("lock") private var nestedGuardedInt: Int = 0
  }
}

class TestFieldGuardedLock() {
  val testField = GuardedByFieldTest()

  fun testExtraQualifiedLock() {
    synchronized(this.testField.lock) { testField.guardedInt == 1 }
  }
}

fun testFieldGuardedLock() {
  val testClass = GuardedByFieldTest()
  testClass.guardedInt = 1
  synchronized(testClass.lock) { testClass.guardedInt = 1 }
}

fun testNonFinalLockWithField() {
  var test = GuardedByFieldTest()
  synchronized(test.lock) { test.guardedInt = 1 }
}
