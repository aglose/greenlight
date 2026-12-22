package gb.complexgetterwithotherfieldref

import com.google.errorprone.annotations.concurrent.GuardedBy

class ComplexGetterWithOtherFieldRef {
  @field:GuardedBy("this") @get:Synchronized @set:Synchronized var fieldWithSyncedAccessors = 0

  @GuardedBy("this")
  val lockedIntWithComplexGetter: Int = 0
    get() {
      this.fieldWithSyncedAccessors++
      return field
    }
}
