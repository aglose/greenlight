package test

import android.os.Build
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import kotlin.system.exitProcess

@RequiresSchemaVersion(major = 1, minor = 200)
fun need() = 1

fun fail(): Nothing = throw Exception()

fun failInferred() = fail()

fun old() = 1

fun oldArg(n: Int) = n

fun a1() {
    if (Build.VERSION.SDK_INT < 33) exitProcess(1)
    need()
}

fun a2() {
    if (Build.VERSION.SDK_INT < 33) fail()
    need()
}

fun a3() {
    if (Build.VERSION.SDK_INT < 33) { old(); fail() }
    need()
}

fun a4() {
    if (Build.VERSION.SDK_INT < 33) { failInferred() }
    need()
}

fun a5() {
    if (Build.VERSION.SDK_INT < 33) oldArg(TODO())
    need()
}

fun a6() {
    if (Build.VERSION.SDK_INT < 33) kotlin.error("")
    need()
}

fun a7() {
    if (Build.VERSION.SDK_INT < 33) old()
    need()
}

fun a8(n: Int) {
    when { Build.VERSION.SDK_INT < 33 -> fail() }
    need()
}

fun a9(n: Int) {
    if (Build.VERSION.SDK_INT >= 33) old() else fail()
    need()
}

fun a10(n: Int) {
    if (Build.VERSION.SDK_INT < 33) { when (n) { 1 -> return } }
    need()
}

fun a11(n: Int) {
    if (Build.VERSION.SDK_INT < 33) { return; old() }
    need()
}

fun a12(n: Int) {
    if (Build.VERSION.SDK_INT < 33) { fail(); old() }
    need()
}

fun a13(n: Int) {
    if (Build.VERSION.SDK_INT < 33) oldArg(return)
    need()
}

fun a14(n: Int?) {
    if (Build.VERSION.SDK_INT < 33) { n ?: return }
    need()
    if (Build.VERSION.SDK_INT < 33) { val x = fail() }
    need()
    if (Build.VERSION.SDK_INT < 33) { n!!.let { return } }
    need()
}

fun a15(n: Int) {
    if (Build.VERSION.SDK_INT < 33) { TODO().toString() }
    need()
}

fun a16(n: Int) {
    if (Build.VERSION.SDK_INT < 33) { if (fail()) old() }
    need()
}

fun a17(n: Int) {
    if (Build.VERSION.SDK_INT < 33) { l@ return }
    need()
}

open class Base(n: Int)

class C1 @RequiresApi(33) constructor(val a: Int = need()) {
    val b = need()

    init { need() }
}

class C2 @RequiresApi(33) constructor(a: Int, val c: Int = need(), d: Int = need()) : Base(need()) {
    val b = need()
    val e by lazy { need() }

    init { need(); listOf(1).forEach { need() } }
}

@RequiresApi(30)
class C3 @RequiresApi(33) constructor(a: Int) {
    init { need() }
}

@RequiresApi(33)
class C4 @RequiresApi(30) constructor(a: Int) {
    init { need() }
}

enum class C5 @RequiresApi(33) constructor(a: Int) {
    A(need());

    init { need() }
}

fun b1(n: Int) {
    if (Build.VERSION.SDK_INT < 33) { when (n) { 1 -> return; else -> fail() } }
    need()
}

fun b2(e: Mode) {
    if (Build.VERSION.SDK_INT < 33) { when (e) { Mode.A -> return; Mode.B -> return } }
    need()
}

fun b3(on: Boolean) {
    val ok = Build.VERSION.SDK_INT >= 33
    if (!ok) fail()
    need()
}

fun b4(on: Boolean) {
    if (on) fail()
    need()
    if (on) old() else exitProcess(2)
    need()
}

fun b5(on: Boolean) {
    if (Build.VERSION.SDK_INT < 33) old() else old()
    need()
    if (Build.VERSION.SDK_INT < 33) Holder().stop()
    need()
}

fun b6() {
    if (Build.VERSION.SDK_INT < 33) listOf(1).forEach { fail() }
    need()
    if (Build.VERSION.SDK_INT < 33) generic<Nothing>()
    need()
    if (Build.VERSION.SDK_INT < 33) nullable()
    need()
    if (Build.VERSION.SDK_INT < 33) Fails.fail("a")
    need()
}

fun <T> generic(): T = throw Exception()

fun nullable(): Nothing? = null

object Fails { fun fail(s: String) { println(s) } }

class Holder { fun stop(): Nothing = throw Exception() }

enum class Mode { A, B }

class D1 @RequiresApi(33) constructor() { init { need() }; val x = need(); fun f() = need() }

class D2 @RequiresApi(33) constructor(n: Int) { init { val o = object : Runnable { val q = need(); override fun run() { need() } } } }

object D3 : Base(need()) { init { need() } }

class D4 { @RequiresApi(33) constructor(n: Int) { need() }; init { need() } }

class D5(n: Int) : Base(need()) { @RequiresApi(33) constructor() : this(need()); init { need() } }
