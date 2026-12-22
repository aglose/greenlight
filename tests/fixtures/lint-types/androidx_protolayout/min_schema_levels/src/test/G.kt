package test

import android.annotation.TargetApi
import android.os.Build
import android.os.Build.VERSION.SDK_INT
import android.os.Build.VERSION_CODES
import android.os.Build.VERSION_CODES.*
import android.os.Build.VERSION_CODES.TIRAMISU as R
import android.os.ext.SdkExtensions
import androidx.annotation.RequiresApi
import androidx.annotation.RequiresExtension
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.IntRange
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import test.lib.*
import test.lib.Api

@RequiresSchemaVersion(major = 1, minor = 200) fun need(a: Any? = null) = 1
private const val MIN = 33
private const val MINT = Build.VERSION_CODES.TIRAMISU
private val minv = 33
private val CODES = listOf(33)

fun a() {
    if (SDK_INT >= R) need()
    if (SDK_INT >= Api.S) need()
    if (SDK_INT >= Api.Q) need()
    if (SDK_INT >= Api.O) need()
    if (SDK_INT >= MIN) need()
    if (SDK_INT >= MINT) need()
    if (SDK_INT >= minv) need()
    if (SDK_INT >= 32 + 1) need()
    if (SDK_INT >= CODES[0]) need()
    if (SDK_INT >= CODES.first()) need()
    if (SDK_INT >= 0x21) need()
    if (SDK_INT >= 3_3) need()
    if (SDK_INT >= 33L) need()
    if (SDK_INT >= 33.toInt()) need()
    if (SDK_INT > 32) need()
    if (32 < SDK_INT) need()
    if (33 <= Build.VERSION.SDK_INT) need()
    if (SDK_INT == 33) need()
    if (SDK_INT == 30) need()
    if (SDK_INT != 30) need() else need()
    if (SDK_INT.compareTo(33) >= 0) need()
    if (SDK_INT - 33 >= 0) need()
    if (SDK_INT in 33..40) need()
    if (SDK_INT in R..Int.MAX_VALUE) need()
    if (SDK_INT !in 1..32) need()
    if (SDK_INT !in 1 until 33) need()
    if (SDK_INT in 33 until 34) need()
    if (SDK_INT in 34 downTo 33) need()
    if (SDK_INT in setOf(33, 34)) need()
    if (SDK_INT in (33..34)) need()
    if (SDK_INT in 33..<40) need()
    if (setOf(33).contains(SDK_INT)) need()
    if ((SDK_INT) >= (33)) need()
    if (Build.VERSION.SDK_INT.toInt() >= 33) need()
    if (SDK_INT >= VERSION_CODES.TIRAMISU) need()
    if (SDK_INT >= TIRAMISU) need()
    if (SDK_INT >= S_V2) need()
    if (SDK_INT > S_V2) need()
    if (SDK_INT >= UPSIDE_DOWN_CAKE) need()
    if (SDK_INT >= VANILLA_ICE_CREAM) need()
    if (SDK_INT >= CUR_DEVELOPMENT) need()
    if (Build.VERSION.CODENAME >= "T") need()
    if (Build.VERSION.PREVIEW_SDK_INT >= 33) need()
    if (Build.VERSION.SDK.toInt() >= 33) need()
    if (Build.VERSION.RELEASE == "13") need()
    if (SdkExtensions.getExtensionVersion(30) >= 5) need()
    if (SdkExtensions.getExtensionVersion(33) >= 33) need()
    if (Math.max(SDK_INT, 1) >= 33) need()
    if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.TIRAMISU) need()
    if (SDK_INT >= 33 == true) need()
    if ((SDK_INT >= 33) != false) need()
    if (!(SDK_INT < 33)) need()
    if (!!(SDK_INT >= 33)) need()
    if ((SDK_INT >= 33).not()) need() else need()
    if (SDK_INT.let { it >= 33 }) need()
    if (minOf(SDK_INT, 40) >= 33) need()
    if (Build::class.java.name == "" && SDK_INT > 32) need()
    if (SDK_INT >= Api.min) need()
    if (Api.cur >= 33) need()
    if (Api.curv >= 33) need()
    if (Api.level() >= 33) need()
    if (getBuildSdkInt() >= 33) need()
}
fun b(ctx: android.content.Context, lv: Int, min: Int = 33, S: Int = 33) {
    val s = SDK_INT; val ok = SDK_INT >= 33; val T = 33; val L = 33; var lvl = 33; lvl = 20
    if (s >= 33) need(); if (ok) need(); if (SDK_INT >= T) need(); if (SDK_INT >= L) need(); if (SDK_INT >= lvl) need(); if (SDK_INT >= lv) need(); if (SDK_INT >= min) need(); if (SDK_INT >= S) need()
    if (ctx.applicationInfo.targetSdkVersion >= 33) need(); if (ok == true) need(); if (ok.not()) need(); if (ok and true) need(); if (ok or false) need(); if (ok xor false) need()
    val x = if (ok) need() else need(); val y = SDK_INT >= 33 && need() > 1; val z = SDK_INT < 33 || need() > 1; ok && need() > 1; !ok || need() > 1; (ok && x > 1) && need() > 1; ok && (x > 1 && need() > 1)
    if (ok) else need(); if (ok) { } else { need() }; if (!ok) { } else { need() }; if (!ok) need() else need()
    val tern = when { ok -> need(); else -> need() }; when { !ok -> need(); else -> need() }; when { !ok -> { }; x > 1 -> need(); else -> need() }; when (SDK_INT) { 33 -> need(); 34, 35 -> need(); 30, 33 -> need(); else -> need() }
    when (SDK_INT) { in 1..32 -> need(); 33 -> need(); else -> need() }; when (SDK_INT) { !in 33..99 -> { }; else -> need() }; when { SDK_INT < 33 -> return; else -> need() }; need()
}
fun c1() { assert(SDK_INT >= 33); need() }
fun c2() { check(SDK_INT >= 33); need() }
fun c3() { require(SDK_INT >= 33) { "x" }; need() }
fun c4() { while (SDK_INT < 33) { return }; need() }
fun c5() { while (SDK_INT >= 33) { need(); break } }
fun c6() { if (SDK_INT < 33) { return } else { }; need() }
fun c7() { if (SDK_INT >= 33) { } else { return }; need() }
fun c8() { if (SDK_INT >= 33) { } else return; need() }
fun c9(x: Int?) { val y = x ?: return; if (SDK_INT < 33) return y.let { }; need() }
fun c10() { SDK_INT >= 33 || return; need() }
fun c11() { (SDK_INT >= 33).takeIf { it } ?: return; need() }
fun c12() { val ok = SDK_INT >= 33; if (!ok) return; need() }
fun c13() { if (SDK_INT < 30) return; if (SDK_INT < 33) return; need() }
fun c14() { for (i in 0..1) { if (SDK_INT < 33) continue; need() } }
fun c15() { for (i in 0..1) { if (SDK_INT < 33) break; need() } }
fun c16(): Int { if (SDK_INT < 33) { println(); return 1 }; val f = { need() }; class L { fun g() = need() }; val o = object : Runnable { override fun run() { need() } }; return f() }
fun c17() { run { if (SDK_INT < 33) return }; need() }
fun c18() { run { if (SDK_INT < 33) return@run; need() }; need() }
fun c19() { if (SDK_INT < 33) { if (minv > 1) return }; need() }
fun c20() { if (SDK_INT < 33) { try { return } catch (e: Exception) { } }; need() }
fun c21() { if (SDK_INT < 33) { while (true) { } }; need() }
fun c22() { try { if (SDK_INT < 33) return } finally { need() }; need() }
fun c23() { fun g() { if (SDK_INT < 33) return }; g(); need() }
fun c24() { val g = { if (SDK_INT < 33) throw Exception() }; g(); need() }
fun c25() { val o = object : Runnable { override fun run() { if (SDK_INT < 33) return } }; need() }
fun c26() { when { SDK_INT < 33 -> return }; need() }
fun c27() { when { SDK_INT >= 33 -> { }; else -> return }; need() }
fun c28() { when (SDK_INT) { in 1..32 -> return }; need() }
fun c29() { when (SDK_INT) { 33 -> { }; else -> return }; need() }
fun c30() { if (SDK_INT < 33) throw AssertionError() ; need() }
fun c31() { if (SDK_INT < 33) return Unit.also { }; need() }
fun c32() { if (SDK_INT < 33) { listOf(1).let { return } }; need() }
fun c33() { if (SDK_INT < 33) println(return); need() }
fun c34(x: Int?) { if (SDK_INT < 33) x ?: return; need() }
fun c35(x: Int?) { if (SDK_INT < 33) { x ?: return; return }; need() }
fun c36() { if (SDK_INT < 33) (l@ return); need() }
fun c37() { if (SDK_INT < 33) TODO("x"); need() }
fun c38() { if (SDK_INT < 33) kotlin.error("x"); need() }
fun c39() { if (SDK_INT < 33) { fail() }; need() }
fun c40() { if (SDK_INT < 33) { fail2(); }; need() }
fun c41() { if (SDK_INT < 33 || Api.on) return; need() }
fun c42() { if (SDK_INT < 33 && Api.on) return; need() }
fun c43() { if (SDK_INT < 33) { val x = return }; need() }
fun c44() { if (SDK_INT < 33) { val (x, y) = throw Exception() }; need() }
fun c45() { if (SDK_INT < 33) null!!; need() }
fun c46() { if (SDK_INT < 33) (null as Int?) ?: throw Exception(); need() }
fun c47() { if (SDK_INT < 33) return@c47; need() }
fun c48() { if (SDK_INT < 33) { "${return}" }; need() }
fun c49() { if (SDK_INT < 33) { @Suppress("x") return }; need() }
fun c50() { if (SDK_INT < 33) { if (true) return else throw Exception() }; need() }
fun c51(x: Api.E) { if (SDK_INT < 33) { when (x) { Api.E.A -> return; Api.E.B -> return } }; need() }
fun c52(x: Api.E) { if (SDK_INT < 33) { when (x) { Api.E.A -> return; else -> { } } }; need() }
fun c53() { if (SDK_INT < 33) Thread.currentThread().run { throw Exception() }; need() }
fun c54() { if (SDK_INT < 33) android.os.Process.killProcess(1); need() }
fun c55() { if (SDK_INT < 33) { Runtime.getRuntime().exit(1) }; need() }
fun c56() { if (SDK_INT < 33) dead; need() }
fun c57() { if (SDK_INT < 33) dead(); need() }
fun c58() { if (SDK_INT < 33) maybeDead(); need() }
fun c59() { if (SDK_INT < 33) deadT<Nothing>(); need() }
fun c60() { if (SDK_INT < 33) { val f: () -> Nothing = { throw Exception() }; f() }; need() }
val dead: Nothing get() = throw Exception()
fun dead() = throw Exception()
fun maybeDead(): Nothing? = null
fun <T> deadT(): T = throw Exception()
fun fail() { }
@RequiresApi(value = 33) fun d1() = need()
@RequiresApi(api = 33) fun d2() = need()
@RequiresApi(MIN) fun d3() = need()
@RequiresApi(R) fun d4() = need()
@RequiresApi(TIRAMISU) fun d5() = need()
@RequiresApi(Api.S) fun d6() = need()
@RequiresApi(minv) fun d7() = need()
@RequiresApi(32 + 1) fun d8() = need()
@RequiresApi(Build.VERSION_CODES.S) fun d9() = need()
@TargetApi(Build.VERSION_CODES.TIRAMISU) fun d10() = need()
@RequiresExtension(extension = 30, version = 5) fun d11() = need()
@RequiresExtension(extension = Build.VERSION_CODES.TIRAMISU, version = 33) fun d12() = need()
@IntRange(from = 33) fun d13() = need()
@androidx.annotation.RequiresApi(33) fun d14() = need()
@android.annotation.TargetApi(value = 33) fun d15() = need()
@[RequiresApi(33) Deprecated("")] fun d16() = need()
@get:RequiresApi(33) val d17 = need()
@field:RequiresApi(33) val d18 = need()
@RequiresApi(33) var d19 = 1; set(v) { field = need() }
class D20(@RequiresApi(33) val a: Int = need(), @RequiresApi(33) b: Int = need(), @param:RequiresApi(33) val c: Int = need(), @get:RequiresApi(33) val d: Int = need(), @field:RequiresApi(33) val e: Int = need(), @property:RequiresApi(33) val f: Int = need())
fun d21(@RequiresApi(33) a: Int = need(), b: @RequiresApi(33) Int = need()) { listOf(1).map { @RequiresApi(33) fun x() = need(); need() } }
class D22 { @RequiresApi(33) companion object { val a = need() }; @RequiresApi(33) init { need() }; val o = @RequiresApi(33) object : Runnable { override fun run() { need() } } }
enum class D23 { @RequiresApi(33) A { override fun f() = need() }, @RequiresApi(33) B { val x = need(); init { need() } }; open fun f() = need() }
interface D24 { @RequiresApi(33) fun a() = need(); @RequiresApi(33) val b get() = need() }
class D25 : D24 { override fun a() = need(); override val b get() = need() }
@RequiresApi(33) open class D26 { class N { fun f() = need() }; fun g() = need() }
class D27 : D26() { fun f() = need() }
@RequiresApi(33) fun d28(a: Int = need()) = need()
fun d29() { val o = object : Runnable { @RequiresApi(33) override fun run() { need() } }; @RequiresApi(33) val x = need(); @TargetApi(33) run { need() }; val l = @RequiresApi(33) { need() } }
