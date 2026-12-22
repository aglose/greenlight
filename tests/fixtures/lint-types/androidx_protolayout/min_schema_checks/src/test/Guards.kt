package test

import android.annotation.SuppressLint
import android.annotation.TargetApi
import android.os.Build
import android.os.Build.VERSION.SDK_INT as API
import android.os.ext.SdkExtensions
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200)
fun need() = 1

@RequiresSchemaVersion(major = 1, minor = 300)
fun need34() = 1

const val T = 33
const val U = T + 1
private const val S = 31
val notConst = 33

@Retention(AnnotationRetention.BINARY)
annotation class NeedsT

@RequiresApi(33)
annotation class NeedsT2

fun aliased(o: Any, on: Boolean, i: Int) {
    if (API >= 33) need()
    if (API >= T) need()
    if (Build.VERSION.SDK_INT >= T) need()
    if (Build.VERSION.SDK_INT >= U) need34()
    if (Build.VERSION.SDK_INT >= S) need()
    if (Build.VERSION.SDK_INT >= notConst) need()
    if (Build.VERSION.SDK_INT >= i) need()
    if (Build.VERSION.SDK_INT.compareTo(33) >= 0) need()
    if (Build.VERSION.SDK_INT + 1 >= 34) need()
    if (Build.VERSION.SDK_INT >= 33 == true) need()
    if ((Build.VERSION.SDK_INT >= 33) == true) need()
    if ((Build.VERSION.SDK_INT >= 33) == false) need()
    if (true == (Build.VERSION.SDK_INT >= 33)) need()
    if (Build.VERSION.SDK_INT > 33 - 1) need()
    if (!(Build.VERSION.SDK_INT < 33)) need()
    if (!(on || Build.VERSION.SDK_INT < 33)) need()
    if (!(on && Build.VERSION.SDK_INT < 33)) need()
    if (on && (o is String || Build.VERSION.SDK_INT >= 33)) need()
    if (Build.VERSION.SDK_INT >= 33 && on || Build.VERSION.SDK_INT >= 34) need()
    if (Build.VERSION.SDK_INT >= 33 and on) need()
    if (Build.VERSION.CODENAME == "Tiramisu") need()
    if (Build.VERSION.SDK_INT_FULL >= 3300000) need()
    if (SdkExtensions.getExtensionVersion(33) >= 1) need()
    if (Build.VERSION.PREVIEW_SDK_INT >= 33) need()
    if (Build.VERSION.SDK_INT in listOf(33, 34)) need()
    if (Build.VERSION.SDK_INT !in 0..32) need()
    if (Build.VERSION.SDK_INT !in 0 until 33) need()
    if (Build.VERSION.SDK_INT in 33 until 35) need()
    if (Build.VERSION.SDK_INT in 33..Int.MAX_VALUE) need()
    if (maxOf(Build.VERSION.SDK_INT, 33) >= 33) need()
    if (Build.VERSION.SDK_INT >= 33) Unit else need()
    if (33 < Build.VERSION.SDK_INT) need()
    if (32 < Build.VERSION.SDK_INT) need()
    if (33 > Build.VERSION.SDK_INT) need() else need()
    if (33 == Build.VERSION.SDK_INT) need()
    val sdk = Build.VERSION.SDK_INT
    if (sdk >= 33) need()
    var ok = Build.VERSION.SDK_INT >= 33
    if (ok) need()
    val ok2 = if (on) Build.VERSION.SDK_INT >= 33 else false
    if (ok2) need()
    val ok3 = Build.VERSION.SDK_INT >= 33 && on
    if (ok3) need()
}

fun exits(on: Boolean, i: Int?) {
    if (Build.VERSION.SDK_INT < 33 && on) return
    need()
}

fun exits2(on: Boolean) {
    if (on || Build.VERSION.SDK_INT < 33) return
    need()
}

fun exits3(on: Boolean): Int {
    if (Build.VERSION.SDK_INT < 33) { if (on) return 1 }
    need()
    if (Build.VERSION.SDK_INT < 33) { if (on) return 1 else return 2 }
    return need()
}

fun exits4(i: Int?) {
    val x = i ?: return
    if (API < T) return
    need()
}

fun exits5() {
    if (API < 33) { println(); return }
    try { need() } catch (e: Throwable) { need() }
    val a = { need() }
    fun f() = need()
    class C { fun g() = need(); val h = need(); init { need() } }
}

fun exits6(): Int = run {
    if (API < 33) return@run 1
    need()
}

fun exits7(): Int = run {
    if (API < 33) return 1
    need()
}

fun exits8() {
    run { if (API < 33) return }
    need()
}

fun exits9() {
    when (API) { in 0..32 -> return }
    need()
}

fun exits10() {
    when { API >= 33 -> {}; else -> return }
    need()
}

fun exits11() {
    val ok = API >= 33
    if (!ok) return
    need()
    if (!ok) throw Exception() else need()
}

fun exits12() {
    if (API >= 33) return
    need()
}

fun exits13() {
    if (API < 33) TODO()
    need()
}

fun exits14() {
    if (API < 33) System.exit(1)
    need()
    if (API < 33) kotlin.system.exitProcess(1)
    need()
}

fun exits15() {
    API >= 33 || return
    need()
}

fun exits16() {
    if (API < 33) fail()
    need()
}

fun fail(): Nothing = throw Exception()

@TargetApi(33) @RequiresApi(30) fun two() = need()

@RequiresApi(30) @TargetApi(33) fun two2() = need()

@RequiresApi(T) fun byConst() = need()
@RequiresApi(U) fun byConst2() = need34()
@RequiresApi(S) fun byConst3() = need()
@RequiresApi(value = 33) fun byValue() = need()
@RequiresApi(api = 33, value = 1) fun byBoth() = need()
@RequiresApi(value = 33, api = 1) fun byBoth2() = need()
@RequiresApi(1) fun byOne() = need()
@TargetApi(value = 33) fun byTarget() = need()
@TargetApi(Build.VERSION_CODES.TIRAMISU) fun byTarget2() = need()
@NeedsT fun byOther() = need()
@NeedsT2 fun byMeta() = need()
@SuppressLint("ProtoLayoutMinSchema", "NewApi") fun byLint() = need()
@Suppress("AndroidLintProtoLayoutMinSchema") fun byLint2() = need()
@Suppress("all") fun byLint3() = need()
@SuppressLint("all") fun byLint4() = need()

fun byParam(@RequiresApi(33) p: Int = need()) = 1

fun byExpr() {
    @RequiresApi(33) need()
    @SuppressLint("ProtoLayoutMinSchema") val a = need()
    //noinspection ProtoLayoutMinSchema
    need()
    need() //noinspection ProtoLayoutMinSchema
}

@RequiresApi(33)
interface I33 {
    fun f() = need()
    companion object { val a = need() }
}

@RequiresApi(33)
enum class E33 { A { val b = need() }; val a = need() }

@RequiresApi(33)
object O33 { val a = need(); init { need() }; val b by lazy { need() } }

class C33 @RequiresApi(33) constructor(val a: Int = need()) {
    val b = need()
    init { need() }
    @RequiresApi(33) constructor(s: String) : this(need()) { need() }
}

@get:RequiresApi(33) val pg get() = need()
@RequiresApi(33) val pp get() = need()
@RequiresApi(33) val pf = need()
@RequiresApi(33) val pl by lazy { need() }

@RequiresSchemaVersion(major = 1, minor = 200) @RequiresApi(34) fun mixed() = need34()
@RequiresSchemaVersion(major = 1, minor = 300) fun covered() { need(); need34(); val o = object { @RequiresSchemaVersion(major = 1, minor = 101) fun f() = need() } }
@RequiresSchemaVersion(major = 1, minor = 0x12C) fun hex() = need()
@RequiresSchemaVersion(major = 1, minor = +300) fun signed() = need()
@RequiresSchemaVersion(major = 1, minor = (300)) fun paren() = need()
