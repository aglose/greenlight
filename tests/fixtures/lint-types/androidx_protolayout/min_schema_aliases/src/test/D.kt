@file:Suppress("unused")

package test

import android.annotation.SuppressLint
import android.annotation.TargetApi
import android.os.Build
import android.os.Build.VERSION.SDK_INT
import android.os.Build.VERSION_CODES.*
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import kotlin.jvm.JvmStatic as Static

@RequiresSchemaVersion(major = 1, minor = 200)
fun need() = 1

@RequiresSchemaVersion(1, 300)
fun need300() = 1

@RequiresSchemaVersion(minor = 200, major = 2)
fun need2() = 1

const val MINOR = 200

@RequiresSchemaVersion(major = 1, minor = MINOR + 100)
fun needConst() = 1

fun die(): Nothing = TODO()

fun older() {}

fun w1(n: Int) {
    when { SDK_INT < 33 -> die() }
    need()
}

fun w2(n: Int) {
    when (SDK_INT) { 31, 32 -> die(); else -> older() }
    need()
}

fun w3(n: Int) {
    when { SDK_INT >= 33 -> older(); else -> error("no") }
    need()
}

fun w4(n: Int) {
    if (SDK_INT < TIRAMISU) TODO()
    need()
}

fun w5(n: Int) {
    if (SDK_INT < 33) { older(); older() }
    need()
}

fun w6(n: Int) {
    if (SDK_INT < 33) throw IllegalStateException()
    need(); need300()
}

fun w7(n: Int) {
    if (SDK_INT < 33) { val a = older(); while (true) { return } }
    need()
}

fun w8(n: Int) {
    for (i in 0..n) { if (SDK_INT < 33) continue; need() }
    for (i in 0..n) { if (SDK_INT < 33) break; need() }
    need()
}

fun w9(n: Int) {
    if (SDK_INT < 33) { try { die() } finally { older() } }
    need()
}

fun w10(n: Int) {
    if (SDK_INT < 33) { older().let { die() } }
    need()
}

fun w11(n: Int) {
    if (SDK_INT < 33) { n.let { return } }
    need()
}

fun w12(s: String?) {
    if (SDK_INT < 33) { s ?: die() }
    need()
}

fun w13(s: String?) {
    if (SDK_INT < 33) { val t = s ?: return }
    need()
}

fun w14(s: String?) {
    if (SDK_INT < 33) older() else return
    need()
}

fun w15(s: String?) {
    check(SDK_INT >= 33)
    need()
    require(SDK_INT >= 33) { "a" }
    need()
}

fun w16(s: String?) {
    val ok = SDK_INT >= 33 || die()
    need()
    val o = if (SDK_INT < 33) die() else 1
    need()
}

fun w17(s: String?) {
    if (SDK_INT < 33) { fun inner(): Int { return 1 } ; inner() }
    need()
    if (SDK_INT < 33) { val l = fun(): Int { return 1 }; l() }
    need()
}

fun w18(s: String?) {
    if (!isAtLeastT()) die()
    need()
}

fun w19(s: String?) {
    if (!isAtLeastT()) older()
    need()
}

@ChecksSdkIntAtLeast(api = 33)
fun isAtLeastT() = SDK_INT >= 33

@SuppressLint("ProtoLayoutMinSchema") fun s1() = need()

@Suppress("ProtoLayoutMinSchema") class S2 { val a = need() }

fun s3() {
    //noinspection ProtoLayoutMinSchema
    need()
    @Suppress("ProtoLayoutMinSchema") need()
    @SuppressLint("ProtoLayoutMinSchema") val a = need()
    need() //noinspection ProtoLayoutMinSchema
    val é = "ü😀"; need()
}

@TargetApi(33) fun t1() = need() + need300()

@RequiresApi(api = 34) class T2 { init { need300() }; companion object { @Static fun f() = need300() } }

class T3 @TargetApi(33) constructor(n: Int = 1) { init { need(); need300() } }

class U {
    companion object {
        @Static fun f() = need()
        @kotlin.jvm.JvmStatic fun g() = need()
        @JvmStatic fun <T> h(t: T) = need()
        @JvmStatic @JvmOverloads fun i(n: Int = need()) = need()
        @JvmStatic @JvmName("jj") fun j() = need()
        @JvmStatic external fun k(n: Int = need())
        @JvmStatic var v: Int
            get() = need()
            set(value) { need() }
        @JvmStatic @Suppress("ProtoLayoutMinSchema") fun l() = need()
        @JvmStatic private fun m(f: () -> Int = { need() }) = f()
    }
}

fun misc() { need2(); needConst(); need300() }
