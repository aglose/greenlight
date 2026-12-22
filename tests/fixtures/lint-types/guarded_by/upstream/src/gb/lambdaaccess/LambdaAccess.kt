package gb.lambdaaccess

import com.google.errorprone.annotations.concurrent.GuardedBy
import com.google.android.tools.lint.checks.inputs.libs.guardedByInternalClass
import com.google.android.tools.lint.checks.inputs.libs.mixedLambdaFun
import com.google.android.tools.lint.checks.inputs.libs.unsafeLambdaFun

class LambdaAccessTestClass() {
  val lock = Object()

  @GuardedBy("lock") private var guardedInt = 0

  @GuardedBy("lock") fun guardedFun(int: Int) {}

  fun testFunWithLambdaArg() {
    synchronized(lock) {
      funWithLambda {
        guardedInt = 1
      }
    }
  }

  fun testLetAllowed() {
    val someInt: Int? = 1
    synchronized(lock) { someInt?.let { guardedInt = it } }
  }

  fun testMethodRefAllowed() {
    val someInt: Int? = 1
    synchronized(lock) {
      // TODO(b/177928514): Support this case; do more than simply look for method references.
      someInt?.safeLambdaFun(::guardedFun)
    }
  }

  fun testMethodRefNotAllowed() {
    val someInt: Int? = 1
    synchronized(lock) {
      someInt?.unsafeLambdaFun(::guardedFun)
    }
  }

  fun testSafeLambdaFunAllowed() {
    val someInt: Int? = 1
    synchronized(lock) { someInt?.safeLambdaFun { guardedInt = it } }
  }

  fun testUnsafeLambdaFunNotAllowed() {
    val someInt: Int? = 1
    synchronized(lock) {
      someInt?.unsafeLambdaFun {
        guardedInt = it
      }
    }
  }

  fun testNoInlineNotAllowed() {
    synchronized(lock) {
      mixedLambdaFun(
        {},
        {
          guardedInt = 1
        },
        {},
      )
    }
  }

  fun testCrossInlineNotAllowed() {
    synchronized(lock) {
      mixedLambdaFun(
        {},
        {},
        {
          guardedInt = 1
        },
      )
    }
  }

  fun testInlineAllowed() {
    synchronized(lock) { mixedLambdaFun({ guardedInt = 1 }, {}, {}) }
  }

  fun testLocalNoInlineDisallowed() {
    synchronized(lock) {
      localUnsafeLambdaFun {
        guardedInt = 1
      }
    }
  }

  private inline fun Int.safeLambdaFun(safeLambda: (Int) -> Unit) {
    safeLambda(this)
  }

  private inline fun localUnsafeLambdaFun(noinline unsafeLambda: () -> Unit) {
    unsafeLambda()
  }

  private fun funWithLambda(lambda: () -> Unit) {}

  private fun randomFun() {}
}
