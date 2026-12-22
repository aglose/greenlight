// Guards that name a constructor.
package taken.ctor

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantLock

open class Co {
    @GuardedBy("Co()") private var a = 1
    @GuardedBy("Co.Co()") private var b = 1
    @GuardedBy("Co.this.Co()") private var c = 1
    @GuardedBy("Object()") private var d = 1
    fun f() { a; b; c; d; synchronized(Co()) { a; b; c; d } }
    class Ne { @GuardedBy("Co()") private var a = 1; @GuardedBy("Ne()") private var b = 1; fun f() { a; b } }
    inner class In { @GuardedBy("Co()") private var a = 1; fun f() { a } }
    companion object { @GuardedBy("Co()") private var a = 1; @GuardedBy("Companion()") private var b = 1; fun f() { a; b } }
}
class Cs : Co() { @GuardedBy("Co()") private var a = 1; @GuardedBy("Cs()") private var b = 1; fun k() { a; b } }
class Two(i: Int) { constructor() : this(1); @GuardedBy("Two()") private var a = 1; fun f() { a } }
class Dfl(i: Int = 1) { @GuardedBy("Dfl()") private var a = 1; fun f() { a } }
interface Ci { @GuardedBy("Ci()") fun g() = 1; fun f() { g() } }
object Ob { @GuardedBy("Ob()") private var a = 1; fun f() { a } }
enum class Ce { A; @GuardedBy("Ce()") private var a = 1; @GuardedBy("Enum()") private var b = 1; fun f() { a; b } }
class Lk : ReentrantLock() { @GuardedBy("ReentrantLock()") private var a = 1; fun f() { a } }
class An { val x = object : Co() { @GuardedBy("Co()") private var a = 1; @GuardedBy("An()") private var b = 1; fun k() { a; b } } }
@GuardedBy("CtorKt()") fun top() = 1
fun u() { top() }
annotation class Ca(val i: Int) { companion object { @GuardedBy("Ca()") private var a = 1; fun f() { a } } }
