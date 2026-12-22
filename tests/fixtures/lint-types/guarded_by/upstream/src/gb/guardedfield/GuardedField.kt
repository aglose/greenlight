package gb.guardedfield

import com.google.errorprone.annotations.concurrent.GuardedBy
import kotlinx.coroutines.sync.Mutex
import java.util.concurrent.locks.Lock

class GuardedFieldTest() {
  @GuardedBy("this") private var _lockedInt: Int = 0
  @GuardedBy("this") private var _lockedString: String = ""
  private val mutex = Mutex()
  @GuardedBy("mutex") private var _mutexGuardedInt: Int = 0

  fun testNoImplicitLock() {
    _lockedInt = 1
    _lockedInt == 1
    _lockedInt.inc()
    _lockedString.length
  }

  fun testQualifiedExpression() {
    this._lockedInt = 1
    this._lockedInt == 1
  }
}
