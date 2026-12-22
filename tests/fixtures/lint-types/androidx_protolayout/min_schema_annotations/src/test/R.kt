package test

import android.annotation.SuppressLint
import android.os.Build
import android.os.Build.VERSION.SDK_INT
import android.os.Build.VERSION_CODES.TIRAMISU
import android.os.Build.VERSION_CODES.S
import androidx.annotation.RequiresApi
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import androidx.wear.protolayout.expression.RequiresSchemaVersion as Rsv
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder

@RequiresSchemaVersion(major = 1, minor = 200) fun need(a: Any? = null) = 1
@RequiresSchemaVersion(major = 1, minor = 2_00) fun m1() = 1
@RequiresSchemaVersion(major = 1, minor = 0xC8) fun m2() = 1
@RequiresSchemaVersion(minor = 300, major = 1) fun m3() = 1
@RequiresSchemaVersion(major = 2, minor = 0) fun m4() = 1
@RequiresSchemaVersion(major = 2, minor = 100) fun m5() = 1
@RequiresSchemaVersion(major = 1, minor = 100) fun m6() = 1
@RequiresSchemaVersion(major = 1, minor = 101) fun m7() = 1
@RequiresSchemaVersion(major = 0, minor = 200) fun m8() = 1
@RequiresSchemaVersion(major = 1, minor = -200) fun m9() = 1
@RequiresSchemaVersion(major = 1, minor = +200) fun m10() = 1
@RequiresSchemaVersion(major = 1, minor = (200)) fun m11() = 1
@RequiresSchemaVersion(major = 1, minor = 100 + 100) fun m12() = 1
@RequiresSchemaVersion(major = 1) fun m13() = 1
@RequiresSchemaVersion(1, 200) fun m14() = 1
@RequiresSchemaVersion fun m15() = 1
@RequiresSchemaVersion(major = 1, minor = 700) fun m16() = 1
@RequiresSchemaVersion(major = 1, minor = 0b11001000) fun m17() = 1
@Rsv(major = 1, minor = 200) fun m18() = 1
@[RequiresSchemaVersion(major = 1, minor = 200)] fun m19() = 1
@RequiresSchemaVersion(major = 1, minor = 200) @RequiresSchemaVersion(major = 1, minor = 300) fun m22() = 1
@androidx.wear.protolayout.expression.RequiresSchemaVersion(major = 1, minor = 200) fun m23() = 1
@RequiresSchemaVersion(major = 1, minor = 200,) fun m27() = 1
fun a() { m1(); m2(); m3(); m4(); m5(); m6(); m7(); m8(); m9(); m10(); m11(); m12(); m13(); m14(); m15(); m16(); m17(); m18(); m19(); m22(); m23(); m27() }
fun b() { if (SDK_INT >= 33) { m3(); m4(); m5(); m7(); m16(); need() }; if (SDK_INT >= 34) { m3(); m4(); m16() }; if (SDK_INT >= 99) m16() }
@Rsv(major = 2, minor = 0) fun c() { need(); m3(); m4(); m5(); m16() }
@RequiresSchemaVersion(major = 1, minor = 2_00) fun d() { need(); m3() }
@RequiresSchemaVersion(major = 1, minor = 100 + 100) fun e() { need(); m3() }
@RequiresSchemaVersion(major = 1) fun e2() { need() }
@RequiresSchemaVersion fun e3() { need() }
@RequiresSchemaVersion(1, 200) fun e4() { need() }
@RequiresSchemaVersion(major = 1, minor = 100) @RequiresSchemaVersion(major = 1, minor = 300) fun e5() { need() }
@receiver:RequiresSchemaVersion(major = 1, minor = 200) fun Int.e6() = need()
@RequiresSchemaVersion(major = 1, minor = 200) val f1 = need()
@get:RequiresSchemaVersion(major = 1, minor = 200) val f2 = need()
@field:RequiresSchemaVersion(major = 1, minor = 200) val f3 = need()
@property:RequiresSchemaVersion(major = 1, minor = 200) val f4 = need()
@RequiresSchemaVersion(major = 1, minor = 200) val f5 get() = need()
@get:RequiresSchemaVersion(major = 1, minor = 200) val f6 get() = need()
val f7 @RequiresSchemaVersion(major = 1, minor = 200) get() = need()
@set:RequiresSchemaVersion(major = 1, minor = 200) var f8 = 1; get() = need(); set(v) { field = need() }
@RequiresSchemaVersion(major = 1, minor = 200) val f9 by lazy { need() }
@RequiresSchemaVersion(major = 1, minor = 200) val f10 = object : Runnable { val x = need(); override fun run() { need() }; init { need() } }
@RequiresSchemaVersion(major = 1, minor = 200) val f11 = { need(); fun() { need() } }
@RequiresSchemaVersion(major = 1, minor = 200) val f12 = run { class L { val x = need(); init { need() }; fun f() = need() }; val y = need(); fun g() = need(); need() }
fun g() { @RequiresSchemaVersion(major = 1, minor = 200) val x = need(); @RequiresSchemaVersion(major = 1, minor = 200) fun y() = need(); val z = @RequiresSchemaVersion(major = 1, minor = 200) { need() }; @RequiresSchemaVersion(major = 1, minor = 200) need(); val w = need(run { val v = need(); v }) }
@RequiresSchemaVersion(major = 1, minor = 200) fun h() { val x = need(); fun y() = need(); val z = { need() }; object : Runnable { override fun run() { need() }; val a = need(); init { need() } }; class L(val b: Int = need()) { val a = need(); fun c() = need(); init { need() } } }
class I(@RequiresSchemaVersion(major = 1, minor = 200) val a: Int = need(), @get:RequiresSchemaVersion(major = 1, minor = 200) val b: Int = need(), @param:RequiresSchemaVersion(major = 1, minor = 200) val c: Int = need(), @field:RequiresSchemaVersion(major = 1, minor = 200) val d: Int = need(), @RequiresSchemaVersion(major = 1, minor = 200) e: Int = need())
class J @RequiresSchemaVersion(major = 1, minor = 200) constructor(val a: Int = need(), b: Int = need()) { val c = need(); init { need() }; constructor() : this(need()) { need() } }
class K(val a: Int = 1) { init { need() }; @RequiresSchemaVersion(major = 1, minor = 200) constructor(s: String, t: Int = need()) : this(need()) { need() }; companion object { @RequiresSchemaVersion(major = 1, minor = 200) @JvmStatic fun f(a: Int = need()) = need(); @JvmStatic @get:RequiresSchemaVersion(major = 1, minor = 200) val g get() = need(); @RequiresSchemaVersion(major = 1, minor = 200) @JvmField val h = need() } }
@RequiresSchemaVersion(major = 1, minor = 200) interface L { fun f() = need(); class M { val x = need() } }
enum class N(val a: Int = 1) { @RequiresSchemaVersion(major = 1, minor = 200) A(need()) { val x = need(); override fun f() = need() }, B(need()); open fun f() = 1 }
fun o(@RequiresSchemaVersion(major = 1, minor = 200) a: Int = need(), b: Int = need()) = a + b
fun p() { for (@RequiresSchemaVersion(major = 1, minor = 200) i in need()..2) need(); try { } catch (@RequiresSchemaVersion(major = 1, minor = 200) e: Exception) { need() }; listOf(1).map { @RequiresSchemaVersion(major = 1, minor = 200) x -> need(x) }; listOf(1).map(fun(x: Int): Int { return need(x) }) }
fun q() { if (SDK_INT >= TIRAMISU) need(); if (SDK_INT >= S) need(); if (SDK_INT >= Build.VERSION_CODES.TIRAMISU) need(); if (SDK_INT >= Build.VERSION_CODES.S) need(); if (SDK_INT < TIRAMISU) return; need() }
fun q2() { if (SDK_INT < S) return; need() }
@RequiresApi(S) fun q3() = need()
@RequiresApi(TIRAMISU) fun q4() = need()
@RequiresApi(Build.VERSION_CODES.S) fun q5() = need()
fun r(d: DeviceParameters) = Builder(d)
