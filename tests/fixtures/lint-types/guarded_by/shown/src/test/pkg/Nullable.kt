package test.pkg

import androidx.annotation.GuardedBy
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

open class Session {
    @GuardedBy("this") var state = 0
    @get:GuardedBy("this") val open: Boolean get() = true
    @GuardedBy("this") fun close() {}
    @GuardedBy("this") private var hidden = 0
    @GuardedBy("this") protected var kept = 0
    @GuardedBy("this") protected fun keep() {}
    @GuardedBy("this") private fun hide() {}
    fun touch(other: Session, sub: SubSession, s: Session?) {
        other.hidden++
        other.kept++
        other.hide()
        sub.kept++
        sub.keep()
        s?.hidden
        s?.apply { hidden++; hide(); kept++ }
        s?.run { state }
        other.apply { hidden++; hide(); keep() }
        sub.run { kept++; keep() }
    }
}

class SubSession : Session() {
    fun use(other: Session, same: SubSession) {
        kept++
        keep()
        same.kept++
        same.keep()
        same.apply { kept++; keep() }
        super.kept
        super.keep()
        this.kept
        this@SubSession.keep()
        other.apply { state++ }
        with(same) { kept }
    }
}

val hidden = 0
val kept = 0
fun hide() {}
fun keep() {}
val state = 0
val open = false
fun close() {}

fun nullable(s: Session?, all: List<Session?>, map: Map<String, Session>) {
    s.run { state }
    s.apply { close(); open }
    with(s) { state; close() }
    with(s!!) { state; close() }
    s?.run { state; close(); open }
    s?.let { it.state; it.close() }
    s.let { it?.state; it?.close() }
    all.forEach { it?.run { state } }
    all.forEach { it.run { state } }
    all.firstOrNull()?.apply { state; close() }
    all.first().apply { state; close() }
    map["a"].apply { state }
    map["a"]?.apply { state }
    map.getValue("a").apply { state }
    if (s != null) s.run { state; close() }
    if (s != null) with(s) { state; close() }
    s ?: return
    s.run { state; close() }
    s.apply { state }
}

fun Session?.ext() {
    state
    close()
    this?.state
    this?.close()
    if (this != null) { state; close() }
    if (this == null) return
    state
    this.state
}

fun Session.ext2() {
    hidden
    kept
    hide()
    keep()
    state
}

class Outer(private val current: Session?) {
    private val lock = ReentrantLock()
    @GuardedBy("lock") private var state = 0
    @GuardedBy("lock") private var hidden = 0
    @GuardedBy("lock") private fun hide() {}
    @GuardedBy("lock") private fun close() {}

    fun a() = current.run { state; close() }
    fun b() = current?.run { state; close() }
    fun c() = current?.run { hidden; hide() }
    fun d(s: Session) = s.apply { hidden; hide(); state = 1 }
    fun e(s: Session?) = lock.withLock { s.apply { hidden; hide(); state = 1 } }
    fun f(s: Session?) = synchronized(this) { s?.apply { hidden; hide(); state = 1 } }
    fun g(s: SubSession) = s.apply { kept; keep(); hidden }

    inner class In : Session() {
        fun h() { hidden; hide(); state; kept; keep() }
        fun i(s: Session?) = s.apply { hidden; hide(); state }
    }
    class Nested(val o: Outer) : Session() {
        fun h() { hidden; hide(); state; kept; o.state; o.hide() }
    }
    companion object {
        fun j(o: Outer) = o.apply { state = 2; hide() }
        fun k(o: Outer?) = o?.apply { state = 2; hide() }
        fun l(o: Outer?) = o.apply { this!!.state = 2; this?.hide() }
    }
}
