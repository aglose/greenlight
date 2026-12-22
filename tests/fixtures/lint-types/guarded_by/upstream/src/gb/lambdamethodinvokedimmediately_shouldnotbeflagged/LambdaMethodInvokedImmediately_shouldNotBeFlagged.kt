package gb.lambdamethodinvokedimmediately_shouldnotbeflagged

import com.google.errorprone.annotations.concurrent.GuardedBy
import java.util.Optional

class Test {
  @GuardedBy("this")
  fun guarded() {}

  @GuardedBy("this")
  fun guardedConsumer(x: String) {}

  fun m(opt: Optional<String>) {
    synchronized(this) {
      opt.ifPresent { guarded() }
      opt.ifPresent(this::guardedConsumer)
    }
  }
}
