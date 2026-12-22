package gb.extensionfunction

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock

class ExtensionFunctionTest {
  @GuardedBy("this") private val thisGuardedInt = 1

  @GuardedBy("this")
  fun String.thisGuardedExtFun() {
    thisGuardedInt == 2
  }

  val lock = Object()

  @GuardedBy("lock") private val lockGuardedInt = 1

  @GuardedBy("lock")
  fun String.lockGuardedExtFun() {
    lockGuardedInt == 2
  }

  fun testThisExtFun() {
    val someObj = ""
    someObj.thisGuardedExtFun()
    synchronized(someObj) {
      someObj.thisGuardedExtFun()
    }
    synchronized(this) { someObj.thisGuardedExtFun() }
  }

  fun testLockExtFun() {
    val someObj = ""
    someObj.lockGuardedExtFun()
    synchronized(lock) { someObj.lockGuardedExtFun() }
  }
}
