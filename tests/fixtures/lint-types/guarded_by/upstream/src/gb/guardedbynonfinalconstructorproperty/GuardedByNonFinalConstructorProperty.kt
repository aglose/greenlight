package gb.guardedbynonfinalconstructorproperty

import com.google.errorprone.annotations.concurrent.GuardedBy

class GuardedByNonFinalConstructorProperty(var lock: Any) {
  @GuardedBy("lock") private var int = 0
}
