package gb.fieldasthisguard

import com.google.errorprone.annotations.concurrent.GuardedBy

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
