package gb.lambdareceiverbound

import com.google.errorprone.annotations.concurrent.GuardedBy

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
