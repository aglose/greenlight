package test.pkg

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantLock

class Try(private val lock: ReentrantLock, private val lock2: ReentrantLock) {
    @GuardedBy("lock") private var x = 0
    fun nested() {
        lock.lock()
        try {
            try { x++ } finally { lock.unlock() }
        } finally {
            unknownThing.unlock()
        }
        x++
    }
    fun nested2() {
        lock.lock()
        try {
            try { x++ } finally { lock.unlock() }
            x++
        } finally {
            unknownThing().lock.unlock()
        }
        x++
    }
}
