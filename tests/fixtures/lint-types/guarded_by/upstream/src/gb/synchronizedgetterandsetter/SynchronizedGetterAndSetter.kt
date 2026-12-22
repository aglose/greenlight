package gb.synchronizedgetterandsetter

import com.google.errorprone.annotations.concurrent.GuardedBy

class SynchronizedGetterAndSetter {
  @GuardedBy("this") @get:Synchronized @set:Synchronized var syncedInt = 0

  @GuardedBy("this") @get:Synchronized val finalSyncedInt = 0
}
