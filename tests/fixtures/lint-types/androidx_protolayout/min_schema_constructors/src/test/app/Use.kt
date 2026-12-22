package test.app

import android.os.Build
import android.os.Build.VERSION.SDK_INT
import androidx.annotation.RequiresApi
import test.app.Names as Nm
import test.app.Names.atLeastT as late
import test.app.Names.isTiramisuOrLater as newer
import test.app.Plain as Pl
import test.app.Sdk.atLeast as least
import test.app.Sdk.onT as gate
import test.app.Sdk.t as tt
import test.app.orNewer as on2

fun a1() {
    if (least(33)) need()
    if (Sdk.atLeast(33)) need()
    if (late()) need()
    if (newer(2)) need()
    if (Nm.hasApi33()) need()
    if (Nm.runningOnT()) need()
    if (Nm.isT()) need()
    if (tt) need()
    if (SDK_INT.on2(33)) need()
    if (Sdk.current >= 33) need()
    if (SDK_INT.isT) need()
    if (Sdk.isAtLeastT) need()
    gate { need() }
    Pl { need() }
    Plain { need() }
    plain { need() }
}

class B1 : Plain({ need() })
class B2 : Pl({ need() })
class B3 : Plain { constructor() : super({ need() }) }
val b4 = object : Plain({ need() }) {}
class B5(f: () -> Unit) { constructor() : this({ need() }) }
enum class B6(f: () -> Unit) { A({ need() }) }
class B7 : Plain(fun() { need() })
class B8 : Plain(object : () -> Unit { override fun invoke() { need() } })

open class Taker(r: Runnable) { init { if (SDK_INT >= 33) r.run() } }
class B9 : Taker(Runnable { need() })
class B10 : Taker(object : Runnable { override fun run() { need() } })
fun b11() {
    Taker { need() }
    Taker(Runnable { need() })
    Taker(object : Runnable { override fun run() { need() } })
    val r = Runnable { need() }
    Taker(r)
    val t = object : Taker(object : Runnable { override fun run() { need() } }) {}
}

class C1(private val gate: Gate) { fun f() = gate.ifOpen { need() } }

class C2 {
    private val ok = SDK_INT >= 33
    private val low = SDK_INT < 33
    private val sdk = SDK_INT
    private val both = ok && !low
    private var changing = SDK_INT >= 33
    private val lz by lazy { SDK_INT >= 33 }
    private val got get() = SDK_INT >= 33
    private val late: Boolean
    init { late = SDK_INT >= 33 }
    fun f() {
        if (ok) need()
        if (!low) need()
        if (low) return
        need()
    }
    fun g() {
        if (sdk >= 33) need()
        if (both) need()
        if (changing) need()
        if (lz) need()
        if (got) need()
        if (late) need()
    }
    fun h() { if (!late) return; need() }
    fun i() { if (!lz) return; need() }
    fun j() { if (this.ok) need(); if (C2().ok) need() }
    companion object { private val cok = SDK_INT >= 33; const val T = 33; private const val LOW = 30 }
    fun k() { if (cok) need(); if (SDK_INT >= T) need(); if (SDK_INT >= LOW) need(); if (SDK_INT >= C2.T) need(); if (SDK_INT < T) return; need() }
}

interface D1 { val isAtLeastTiramisu: Boolean; val isRunningTiramisu: Boolean get() = false; val hasApi33: Boolean; val isApi33OrLater: Boolean
    fun f() { if (isAtLeastTiramisu) need(); if (isRunningTiramisu) need(); if (hasApi33) need(); if (isApi33OrLater) need() }
    fun g() { if (!isAtLeastTiramisu) return; need() }
}

class D2 { val isAtLeastT by lazy { false }; var isRunningT: Boolean = false; val isApi33OrLater: Boolean; init { isApi33OrLater = false }; lateinit var isAtLeastS: java.lang.Boolean
    fun f() { if (isAtLeastT) need(); if (isRunningT) need(); if (isApi33OrLater) need() } }

val isAtLeastTop: Boolean by lazy { false }
fun d3(isAtLeastT: Boolean = false) { if (isAtLeastTop) need(); if (isAtLeastT) need(); val isRunningT: Boolean; isRunningT = d4(); if (isRunningT) need() }
fun d4() = true

fun e1(a: Boolean, b: Boolean = false, n: Int) {
    val off = false; val yes = true; var v = false; val s = "a"; val num = 3
    if (SDK_INT >= 33 || off && a) need()
    if (SDK_INT >= 33 || a && off) need()
    if (SDK_INT >= 33 || !yes) need()
    if (SDK_INT >= 33 || b) need()
    if (SDK_INT >= 33 || !b) need()
    if (SDK_INT >= 33 || v) need()
    if (SDK_INT >= 33 || s == "b") need()
    if (SDK_INT >= 33 || s.length > 3) need()
    if (SDK_INT >= 33 || num > n) need()
    if (SDK_INT >= 33 || num > 4) need()
    if (SDK_INT >= 33 || n > 4) need()
    if (SDK_INT >= 33 || a == false) need()
    if (SDK_INT >= 33 || n + 1 > 4) need()
    if (SDK_INT >= 33 || (if (yes) false else true)) need()
    if (SDK_INT >= 33 || s is String) need()
    if (SDK_INT >= 33 || n in 1..2) need()
    if (SDK_INT >= 33 || s.isEmpty()) need()
    if (SDK_INT >= 33 || false.not()) need()
    if (SDK_INT >= 33 || a!!) need()
    if (SDK_INT >= 33 || (a || off)) need()
    if (SDK_INT >= 33 || off || off) need()
    if (SDK_INT >= 33 || off || a) need()
    if (off || SDK_INT >= 33) need()
    if (a || SDK_INT >= 33) need()
    if (SDK_INT < 33 && yes) { } else need()
    if (SDK_INT < 33 && a) { } else need()
    if (!(SDK_INT < 33 && yes)) need()
    if (!(SDK_INT < 33 || off)) need()
    if (SDK_INT < 33 || off) return
    need()
}
fun e2(a: Boolean) { if (SDK_INT < 33 && !a) return; need() }
fun e3(a: Boolean) { val yes = true; if (SDK_INT < 33 && yes) return; need() }
fun e4(a: Boolean) { if (a && SDK_INT < 33) return; need() }
fun e5(a: Boolean) { if (a) { if (SDK_INT < 33) return }; need() }
fun e6(a: Boolean) { if (a) { if (SDK_INT < 33) return } else { need() } }

class F1 { init { if (SDK_INT < 33) TODO() }; companion object { init { need() } }; inner class I { init { need() } } }
class F2 { constructor() { if (SDK_INT < 33) error(""); }; init { need() } }
class F3(n: Int) { init { run { if (SDK_INT < 33) throw Exception() } }; init { listOf(1).forEach { need() } }; init { val r = Runnable { need() }; class L { init { need() } } } }
class F4 { init { need(); if (SDK_INT < 33) throw Exception(); need() }; constructor(); constructor(n: Int) { need() }; constructor(s: String) : super() { need() } }
class F5 : Plain { init { if (SDK_INT < 33) throw Exception() }; constructor() : super({ need() }) { need() } }
@RequiresApi(30) class F6 { init { if (SDK_INT < 33) throw Exception() }; init { need() } }
enum class F7 { A; init { if (SDK_INT < 33) throw Exception() }; init { need() } }
class F8 { init { if (SDK_INT < 33) return@F8 }; init { need() } }
class F9 { init { if (SDK_INT < 30) throw Exception() }; init { need() }; init { if (SDK_INT < 32) throw Exception() }; init { need() } }
