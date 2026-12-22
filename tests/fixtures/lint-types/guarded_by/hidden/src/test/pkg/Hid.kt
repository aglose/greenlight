package test.pkg

import androidx.annotation.GuardedBy

class Hid {
    private val lock = Any()
    @JvmSynthetic val synProp = Any()
    @JvmSynthetic private val synPrivate = Any()
    @field:JvmSynthetic val synField = Any()
    @field:JvmSynthetic private var synVar = Any()
    @JvmSynthetic @JvmField val synJvmField = Any()
    @get:JvmSynthetic val synGet = Any()
    @JvmSynthetic fun synFun(): Any = lock
    @Deprecated("", level = DeprecationLevel.HIDDEN) val hidProp = Any()
    @Deprecated("", level = DeprecationLevel.HIDDEN) private val hidPrivate = Any()
    @get:Deprecated("", level = DeprecationLevel.HIDDEN) val hidGet = Any()
    @Deprecated("", level = DeprecationLevel.HIDDEN) fun hidFun(): Any = lock
    @Deprecated("") val depProp = Any()
    @Deprecated("", ReplaceWith("x"), DeprecationLevel.ERROR) val errProp = Any()
    @GuardedBy("synProp") private var a1 = 0
    @GuardedBy("synPrivate") private var a2 = 0
    @GuardedBy("synField") private var a3 = 0
    @GuardedBy("synVar") private var a4 = 0
    @GuardedBy("synJvmField") private var a5 = 0
    @GuardedBy("synGet") private var a6 = 0
    @GuardedBy("synFun()") private var a7 = 0
    @GuardedBy("hidProp") private var a8 = 0
    @GuardedBy("hidPrivate") private var a9 = 0
    @GuardedBy("hidGet") private var a10 = 0
    @GuardedBy("hidFun()") private var a11 = 0
    @GuardedBy("depProp") private var a12 = 0
    @GuardedBy("errProp") private var a13 = 0
    @GuardedBy("getSynProp()") private var a14 = 0
    @GuardedBy("getSynGet()") private var a15 = 0
    @GuardedBy("getHidProp()") private var a16 = 0
    @GuardedBy("getHidGet()") private var a17 = 0
    @GuardedBy("lock") @JvmSynthetic private var a18 = 0
    @GuardedBy("lock") @JvmSynthetic @JvmField var a19 = 0
    @GuardedBy("lock") @field:JvmSynthetic private var a20 = 0
    @GuardedBy("lock") @Deprecated("", level = DeprecationLevel.HIDDEN) private var a21 = 0
    fun use() {
        a1++; a2++; a3++; a4++; a5++; a6++; a7++; a8++; a9++; a10++; a11++; a12++; a13++; a14++; a15++; a16++; a17++; a18++; a19++; a20++; a21++
        synchronized(synProp) { a1++; a14++ }
        synchronized(synPrivate) { a2++ }
        synchronized(synField) { a3++ }
        synchronized(synVar) { a4++ }
        synchronized(synJvmField) { a5++ }
        synchronized(synGet) { a6++; a15++ }
        synchronized(synFun()) { a7++ }
        synchronized(depProp) { a12++ }
        synchronized(lock) { a18++; a19++; a20++; a21++ }
    }
}
class HidCtor(@JvmSynthetic val lock: Any, @field:JvmSynthetic private val lock2: Any, @get:JvmSynthetic val lock3: Any) {
    @GuardedBy("lock") private var a = 0
    @GuardedBy("lock2") private var b = 0
    @GuardedBy("lock3") private var c = 0
    fun f() { a++; b++; c++; synchronized(lock) { a++ }; synchronized(lock2) { b++ }; synchronized(lock3) { c++ } }
}
@JvmSynthetic private val topSyn = Any()
@GuardedBy("topSyn") private var topA = 0
fun topUse() { topA++; synchronized(topSyn) { topA++ } }
