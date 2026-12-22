package gb.unguardeddefaultaccessor

import com.google.errorprone.annotations.concurrent.GuardedBy

class UnguardedDefaultAccessor {
  @GuardedBy("this")
  @get:GuardedBy("this")
  // `setUnguardedSetterVar` should be guarded by `UnguardedDefaultAccessor.this`
  var unguardedSetterVar = 0
}
