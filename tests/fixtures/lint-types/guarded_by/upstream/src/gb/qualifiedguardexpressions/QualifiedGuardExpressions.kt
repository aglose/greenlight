package gb.qualifiedguardexpressions

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.concurrent.locks.Lock

class QualifiedGuardExpressions {
  val lock = Object()

  @GuardedBy("QualifiedGuardExpressions.this") private val guardedByQualifiedThis = 0
  @GuardedBy("this") private val guardedByUnqualifiedThis = 0

  fun testGuardedByQualifiedThis() {
    guardedByQualifiedThis == 1
    guardedByUnqualifiedThis == 1

    synchronized(this) {
      guardedByQualifiedThis == 1
      guardedByUnqualifiedThis == 1
    }

    synchronized(QualifiedGuardExpressions@ this) {
      guardedByQualifiedThis == 1
      guardedByUnqualifiedThis == 1
    }
  }

  @GuardedBy("this.lock") private val guardedByQualifiedField = 0

  fun testGuardedByQualifiedField() {
    guardedByQualifiedField == 1

    synchronized(lock) { guardedByQualifiedField == 1 }
  }

  @GuardedBy("QualifiedGuardExpressions.this.lock") private val guardedByExtraQualifiedField = 0

  fun testGuardedByExtraQualifiedField() {
    guardedByExtraQualifiedField == 1

    synchronized(lock) { guardedByExtraQualifiedField == 1 }
  }

  @GuardedBy("QualifiedGuardExpressions.lock") private val guardedByInstanceField = 0

  fun testGuardedByInstanceFieldWithoutThis() {
    guardedByInstanceField == 1

    synchronized(lock) { guardedByInstanceField == 1 }
  }

  inner class InnerClass {
    val lock = Object()

    @GuardedBy("QualifiedGuardExpressions.this") private val guardedByOuterClassInstance = 0

    fun testGuardedByOuterClassInstance() {
      guardedByOuterClassInstance == 1

      synchronized(this@QualifiedGuardExpressions) { guardedByOuterClassInstance == 1 }

      synchronized(this) {
        guardedByOuterClassInstance == 1
      }
    }

    @GuardedBy("QualifiedGuardExpressions.this.lock") private val guardedByOuterClassField = 0

    fun testGuardedByOuterClassField() {
      guardedByOuterClassField == 1

      synchronized(this@QualifiedGuardExpressions.lock) { guardedByOuterClassField == 1 }

      synchronized(this.lock) {
        guardedByOuterClassField == 1
      }
    }
  }

  @GuardedBy("companionLock") private val guardedByCompanionField = 0

  fun testGuardedByCompanionField() {
    guardedByCompanionField == 1

    synchronized(companionLock) { guardedByCompanionField == 1 }
  }

  companion object {
    val companionLock = Any()
  }
}
