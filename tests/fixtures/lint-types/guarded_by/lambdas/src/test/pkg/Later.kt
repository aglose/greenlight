package later

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantLock
import kotlinx.coroutines.*

// With the import of `kotlinx.coroutines`, `Runnable` is also an inline function's name.
class Later {
    private val lock = ReentrantLock()
    @GuardedBy("lock") private var count = 1

    fun released() {
        lock.lock()
        Runnable {
            if (lock.tryLock()) {
                try {
                    count++
                } finally {
                    lock.unlock()
                }
            }
        }
        count++
    }

    fun twice() {
        lock.lock()
        Runnable { try { count++ } finally { lock.unlock() } }
        Runnable { try { count++ } finally { lock.unlock() } }
        count++
    }

    fun without() {
        Runnable { try { count++ } finally { lock.unlock() } }
        count++
    }
}
