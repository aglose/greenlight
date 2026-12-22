package gb.selfguardedmembers

import com.google.errorprone.annotations.concurrent.GuardedBy

class SelfGuardedMembers {

  @GuardedBy("itself") private val selfGuardedString = ""

  @GuardedBy("itself") fun selfGuardedFun() {}

  @GuardedBy("this.itself") private val guardedByItself = 0

  private val itself = ""

  fun testSelfGuardedInt() {
    selfGuardedString == ""

    synchronized(selfGuardedString) { selfGuardedString == "" }
  }

  fun testSelfGuardedFun() {
    selfGuardedFun()

    synchronized(selfGuardedFun()) { selfGuardedFun() }
  }

  fun testFieldNamedItself() {
    synchronized(itself) {
      guardedByItself == 0

      selfGuardedFun()
    }
  }
}
