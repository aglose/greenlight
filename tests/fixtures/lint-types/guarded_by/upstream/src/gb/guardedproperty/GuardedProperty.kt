package gb.guardedproperty

import com.google.errorprone.annotations.concurrent.GuardedBy
import androidx.annotation.GuardedBy as AltGuardedBy
import java.util.concurrent.locks.Lock

open class GuardedPropertyTest(@GuardedBy("this") private var constructorInt: Int) {
  @GuardedBy("this") private var lockedInt: Int = 0

  @get:GuardedBy("this")
  var lockedGetter: Int
    get() = 0
    set(value) {}

  @set:GuardedBy("this")
  var lockedSetter: Int
    get() = 0
    set(value) {}

  @GuardedBy("this")
  var lockedIntWithGetter: Int = 0
    get() = field
    set(value) {
      field = value
    }

  @GuardedBy("this")
  // `getLockedIntWithImplicitAccessors` should be guarded by `GuardedPropertyTest.this`
  var lockedIntWithImplicitAccessors: Int = 0

  @GuardedBy("this")
  // accessor
  // `getInternalLockedIntWithImplicitAccessors` should be guarded by `GuardedPropertyTest.this`
  // `setInternalLockedIntWithImplicitAccessors` should be guarded by `GuardedPropertyTest.this`
  internal var internalLockedIntWithImplicitAccessors: Int = 0

  public fun getInternalLockedIntWithImplicitAccessors(): Int = 0

  @get:GuardedBy("this") @set:GuardedBy("this") internal var internalLockedAccessors: Int = 0

  @GuardedBy("this") fun guardedFun() {}

  @GuardedBy("nonsense") private var malformedGuardedVar: Int = 0

  @AltGuardedBy("this") private var altGuardedVar: Int = 0

  @field:GuardedBy("this") @get:GuardedBy("this") val publicInt = 0

  init {
    lockedInt = 1
    lockedInt == 1
  }

  @GuardedBy("nonsense") fun testMalformedLockArgument() {}

  fun testNoImplicitLockProperty() {
    lockedInt = 1
    lockedInt == 1
    lockedInt.let {}

    altGuardedVar = 1
    altGuardedVar == 1

    internalLockedAccessors = 1
    internalLockedAccessors == 1
  }

  fun testNoImplicitLockFun() {
    guardedFun()
    synchronized(this) { guardedFun() }
  }

  fun testNoImplicitLockConstructorProperty() {
    constructorInt = 1
    constructorInt == 1
    synchronized(this) { constructorInt = 1 }
  }

  fun testNoImplicitLockGetter() {
    lockedGetter == 1
  }

  fun testNoImplicitLockSetter() {
    lockedSetter = 1
    lockedSetter == 1
  }

  fun testQualifiedRefs() {
    this.lockedInt = 1
    this.lockedInt == 1
    this.guardedFun()
  }

  fun testFunctionRef() {
    val f = this::guardedFun
  }

  @Synchronized
  fun testImplicitLock() {
    lockedInt = 1
    lockedInt == 1
    lockedInt.inc()

    altGuardedVar = 1
    altGuardedVar == 1
    altGuardedVar.inc()
  }

  inner class Inner {
    @Synchronized
    fun m() {
      lockedInt = 1
      lockedInt == 1
    }

    fun testSyncBlock() {
      synchronized(this@GuardedPropertyTest) {
        lockedInt = 1
        lockedInt == 1
      }
    }

    fun testSyncWrongThis() {
      synchronized(this@Inner) {
        lockedInt = 1
        lockedInt == 1
      }
    }
  }

  @Synchronized
  fun testAnonymousClass() {
    object {
      @Synchronized
      fun m() {
        lockedInt = 1
        lockedInt == 1
      }
    }
  }

  @GuardedBy("this")
  fun testTransitiveLock() {
    lockedInt = 1
    lockedInt == 1
  }

  @Synchronized
  fun testLockInLambda() {
    var r = {
      synchronized(this) {
        lockedInt = 1
        lockedInt == 1
      }
      lockedInt = 1
      lockedInt
    }
  }

  fun testSyncBlock() {
    synchronized(this) {
      lockedInt = 1
      lockedInt == 1
    }
  }
}

class ThisGuardedMethodClass() {
  @GuardedBy("this") fun guardedFun() {}
}

class TestFieldAsThisGuard() {
  private val field: ThisGuardedMethodClass = ThisGuardedMethodClass()

  fun testFieldAsThisGuard() {
    field.guardedFun()

    synchronized(this.field) { field.guardedFun() }
  }

  fun testLambdaWithReceiver() {
    val l: TestFieldAsThisGuard.() -> Unit = label@{
      synchronized(this.field) { field.guardedFun() }
      synchronized(field) { this.field.guardedFun() }
      synchronized(this@label.field) { field.guardedFun() }
      synchronized(this@label.field) { this@label.field.guardedFun() }
      synchronized(this@TestFieldAsThisGuard.field) { this@TestFieldAsThisGuard.field.guardedFun() }
      synchronized(this@TestFieldAsThisGuard.field) {
        field.guardedFun()
      }
      synchronized(field) {
        this@TestFieldAsThisGuard.field.guardedFun()
      }
    }
  }
}

open class LambdaReceiverBoundTestSuper {
  val lock = Any()

  @GuardedBy("lock") fun guardedFun() {}
}

class LambdaReceiverBoundTestSub : LambdaReceiverBoundTestSuper() {
  fun testSuperLambdaReceiver() {
    val lambda: LambdaReceiverBoundTestSub.() -> Unit = label@{
      synchronized(this@LambdaReceiverBoundTestSub.lock) {
        guardedFun()

        this.guardedFun()

        this@LambdaReceiverBoundTestSub.guardedFun()
      }

      synchronized(lock) {
        this@LambdaReceiverBoundTestSub.guardedFun()

        guardedFun()

        this.guardedFun()
      }
    }
  }
}

fun testNonFinalLock() {
  var test = GuardedPropertyTest(0)
  synchronized(test) { test.publicInt == 1 }
}

fun testThisLockOutsideClass(test: GuardedPropertyTest) {
  test.publicInt
  synchronized(test) { test.publicInt == 1 }
}

fun testFunctionLockOutsideClass(test: GuardedPropertyTest) {
  test.guardedFun()
  synchronized(test) { test.guardedFun() }
}

fun testThisLockOutsideClass() {
  val test = GuardedPropertyTest(0)
  val otherTest = GuardedPropertyTest(0)
  test.publicInt == 0

  synchronized(test) {
    test.publicInt == 0
    otherTest.publicInt == 0
  }
}

class GuardedPropertyTestContainer {
  val test = GuardedPropertyTest(1)
}

fun testThisLockFromProperty() {
  val testInstance = GuardedPropertyTestContainer()
  testInstance.test.publicInt == 1
  synchronized(testInstance.test) { testInstance.test.publicInt == 1 }
}
