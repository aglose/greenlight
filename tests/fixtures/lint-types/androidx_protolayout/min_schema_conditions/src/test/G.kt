package test

import android.os.Build
import android.os.Build.VERSION.SDK_INT
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import test.util.*
import test.util.annotated as ann
import test.util.flagT as flg
import test.util.isAtLeastT as t13
import test.util.onT as ifT
import test.util.supported as sup

@RequiresSchemaVersion(major = 1, minor = 200)
fun need() = 1

// --- a check in one init block, the call in a later one
class I1 {
    init { if (SDK_INT < 33) throw IllegalStateException() }
    val a = need()
    init { need() }
    fun f() = need()
}

class I2 {
    init { if (SDK_INT < 33) error("no") }
    constructor() { need() }
    constructor(n: Int) : this() { need() }
}

class I3(n: Int) {
    init { need() }
    init { if (SDK_INT < 33) throw IllegalStateException() }
    init { need() }
    constructor() : this(need()) { need() }
}

open class Sup(n: Int)

class I4 : Sup(if (SDK_INT < 33) throw IllegalStateException() else 1) {
    init { need() }
    val b = need()
}

class I5 : Sup {
    constructor() : super(if (SDK_INT < 33) throw IllegalStateException() else 1) { need() }
}

class I6(val a: Int = if (SDK_INT < 33) throw IllegalStateException() else 1) {
    init { need() }
}

fun obj() = object : Runnable {
    init { if (SDK_INT < 33) throw IllegalStateException() }
    val a = need()
    init { need() }
    override fun run() { need() }
}

object I7 {
    init { if (SDK_INT < 33) throw IllegalStateException() }
    init { need() }
}

class I8(val on: Boolean) {
    val x = if (SDK_INT < 33) throw IllegalStateException() else 1
    init { need() }
}

// --- lambdas given to the project's own constructors and to functions by another name
fun l1() {
    Runner { need() }
    Runner({ need() })
    RunnerAlias { need() }
    Later { need() }
    object : OpenRunner({ need() }) {}
    ifT { need() }
    test.util.onT { need() }
    atLeast(33) { need() }
    atLeast(30) { need() }
    onT l@{ need() }
    onT(f = { need() })
    onT(fun() { need() })
    onT((({ need() })))
    onT(@Suppress("x") { need() })
}

class L2 : OpenRunner({ need() })

class L3 : OpenRunner {
    constructor() : super({ need() })
}

class L4(f: () -> Unit) {
    init { if (SDK_INT >= 33) f() }
    constructor() : this({ need() })
}

enum class L5(f: () -> Unit) {
    A({ need() });
    init { if (SDK_INT >= 33) f() }
}

// --- checks by another name
fun n1() {
    if (t13()) need()
    if (sup()) need()
    if (ann()) need()
    if (flg) need()
    if (!t13()) return
    need()
}

fun n2() {
    if (!sup()) return
    need()
}

// --- names that say a version
class V1(val isAtLeastT: Boolean, private val isRunningT: Boolean, val hasT: Boolean) {
    fun f() {
        if (isAtLeastT) need()
        if (isRunningT) need()
        if (hasT) need()
        if (this.isAtLeastT) need()
    }
    fun g() { if (!isAtLeastT) return; need() }
}

abstract class V2 {
    abstract val isAtLeastT: Boolean
    open val isTOrLater = "a".isEmpty()
    val isRunningT = "a".isEmpty()
    var isAtLeastTiramisu = "a".isEmpty()
    lateinit var x: String
    fun f() {
        if (isAtLeastT) need()
        if (isTOrLater) need()
        if (isRunningT) need()
        if (isAtLeastTiramisu) need()
    }
}

interface V3 {
    val isAtLeastT: Boolean
    fun f() { if (isAtLeastT) need() }
}

fun v4(isAtLeastT: Boolean, isRunningT: () -> Boolean) {
    if (isAtLeastT) need()
    if (isRunningT()) need()
}

class V5(val ok: Boolean = SDK_INT >= 33, private val okp: Boolean = SDK_INT >= 33) {
    fun f() { if (ok) need(); if (okp) need() }
    init { if (ok) need(); if (okp) need() }
}

fun v6(ok: Boolean = SDK_INT >= 33) { if (ok) need() }

private val lazyOk by lazy { SDK_INT >= 33 }

fun v7() {
    if (lazyOk) need()
    val here by lazy { SDK_INT >= 33 }
    if (here) need()
}

// --- constants beside ||
fun k1(on: Boolean) {
    if (SDK_INT >= 33 || !ON) need()
    if (SDK_INT >= 33 || OFF) need()
    if (SDK_INT >= 33 || LEVEL > 3) need()
    if (SDK_INT >= 33 || NAME == "phone") need()
    if (SDK_INT >= 33 || Flags.OFF) need()
    if (SDK_INT >= 33 || !Flags.ON) need()
    if (SDK_INT >= 33 || (OFF && on)) need()
    if (SDK_INT >= 33 || (on && OFF)) need()
    if (SDK_INT >= 33 || on == true) need()
    if (SDK_INT >= 33 || android.util.Config.DEBUG) need()
    if (SDK_INT >= 33 || android.util.Config.LOGV) need()
    if (SDK_INT >= 33 || Build.VERSION_CODES.R == 31) need()
    if (SDK_INT >= 33 || !on) need()
    if (SDK_INT >= 33 || "a".isEmpty()) need()
}

fun k2(on: Boolean) {
    if (SDK_INT < 33 && ON) Unit else need()
    if (SDK_INT < 33 && !OFF) Unit else need()
    if (SDK_INT < 33 && LEVEL < 3) Unit else need()
    if (SDK_INT < 33 && !android.util.Config.DEBUG) Unit else need()
    when { SDK_INT < 33 && !OFF -> {}; else -> need() }
    when { SDK_INT >= 33 || !ON -> need(); else -> {} }
}

fun k3() {
    val off = false
    var on = true
    if (SDK_INT >= 33 || off) need()
    if (SDK_INT >= 33 || !on) need()
}

// --- subjects
fun s1(n: Int) {
    when (SDK_INT >= 33) { true -> need(); false -> need() }
    when { n > 1 && SDK_INT >= 33 -> need(); else -> need() }
    when (true) { SDK_INT >= 33 -> need(); else -> need() }
    val level = SDK_INT
    when (level) { in 33..40 -> need(); else -> need() }
    if (level < 33) return
    need()
}

fun s2() {
    if (SDK_INT < 33) try { return } finally { }
    need()
    if (SDK_INT < 33) run { return }
    need()
}

fun s3() {
    if (SDK_INT < 33) (return)
    need()
}

fun s4(n: Int) {
    if (SDK_INT < 33) { when { n > 1 -> return; else -> return } }
    need()
}

fun s5(n: Int): Int {
    if (SDK_INT < 33) { val x = if (n > 1) return 1 else return 2 }
    return need()
}

fun s6(n: Int): Int {
    if (SDK_INT < 33) return@s6 1
    return need()
}

fun s7(n: Int) {
    listOf(1).forEach { if (SDK_INT < 33) return@forEach; need() }
    listOf(1).forEach { if (SDK_INT < 33) return; need() }
    need()
}
