package test

import android.annotation.SuppressLint as Hush
import android.annotation.SuppressLint
import android.os.Build
import android.os.Build.VERSION.SDK_INT
import android.os.Build.VERSION.SDK_INT as `lev el`
import androidx.annotation.RequiresApi as Req
import androidx.annotation.RequiresApi
import androidx.annotation.RequiresApi as `req api`
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.expression.RequiresSchemaVersion as `Req Schema`
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder as `B`
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder as `B B`
import androidx.wear.protolayout.material.layouts.PrimaryLayout as `P L`
import test.o.Obj as `o o`
import test.o.Obj as `oo`
import test.o.far as `farther`
import test.o.far as `far er`
import test.o.Cls as `Cl s`
import test.o.Cls as `Clss`

typealias `T T` = Builder
typealias `TT` = test.o.Cls

@RequiresSchemaVersion(major = 1, minor = 200) fun need(a: Any? = null) = 1
@`Req Schema`(major = 1, minor = 200) fun need2() = 1
@`RequiresSchemaVersion`(major = 1, minor = 200) fun need3() = 1
@RequiresSchemaVersion(`major` = 1, `minor` = 200) fun need4() = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun `need`(b: String) = 1

open class Sp(n: Int = 1)
fun a(d: DeviceParameters) {
    need2(); need3(); need4(); `need`(); `need`(""); `need2`(); test.`need`(); `test`.need()
    `o o`.f(); `oo`.f(); farther(); `farther`(); `far er`(); `Cl s`(); `Clss`(); Clss(); `TT`(); TT(); `o o`.`f`()
    `B`(d); B(d); `B B`(d); `P L`.Builder(d); `T T`(d); `Builder`(d)
    Builder(d).`setResponsiveContentInsetEnabled`(true)
    val b = Builder(d); b.`setResponsiveContentInsetEnabled`(true); `b`.build()
    val c = Builder(d); `c`.setResponsiveContentInsetEnabled(true)
    val `e` = Builder(d); e.setResponsiveContentInsetEnabled(true)
    Builder(d).`apply` { setResponsiveContentInsetEnabled(true) }
    `with`(Builder(d)) { setResponsiveContentInsetEnabled(true) }
    Builder(d).`also` { `it`.setResponsiveContentInsetEnabled(true) }
    Builder(d).`setResponsiveContentInsetEnabled`(false)
    `on yes` { need() }
    onYes { need() }; `onYes` { need() }
}
fun `on yes`(f: () -> Unit) { if (SDK_INT >= 33) f() }
fun onYes(f: () -> Unit) { if (SDK_INT >= 33) f() }
fun `is ok`() = SDK_INT >= 33
val `ok ay` = SDK_INT >= 33
fun b() {
    if (Build.VERSION.`SDK_INT` >= 33) need(); if (`SDK_INT` >= 33) need(); if (`lev el` >= 33) need(); if (SDK_INT >= Build.VERSION_CODES.`TIRAMISU`) need(); if (SDK_INT >= Build.VERSION_CODES.`S`) need()
    if (`is ok`()) need(); if (`ok ay`) need(); val `o k` = SDK_INT >= 33; if (`o k`) need(); if (Build.`VERSION`.SDK_INT >= 33) need(); if (`Build`.VERSION.SDK_INT >= 33) need()
    val v = SDK_INT >= 33; if (`v`) need(); val `w` = SDK_INT >= 33; if (w) need()
}
fun b2() { if (`SDK_INT` < 33) return; need() }
fun b3() { if (SDK_INT < 33) `error`("x"); need() }
fun b4() { if (SDK_INT < 33) `TODO`(); need() }
fun b5() { if (`SDK_INT` < 33) `error`("x"); need() }
@`Suppress`("ProtoLayoutMinSchema") fun c1() = need()
@`SuppressLint`("ProtoLayoutMinSchema") fun c2() = need()
@`RequiresApi`(33) fun c3() = need()
@kotlin.`Suppress`("ProtoLayoutMinSchema") fun c4() = need()
@`req api`(33) fun c5() = need()
@androidx.annotation.`RequiresApi`(33) fun c6() = need()
@RequiresApi(`api` = 33) fun c7() = need()

class D1 @Hush("ProtoLayoutMinSchema") constructor(n: Int) : Sp(need()) { init { need() } }
class D2 @Req(33) constructor(n: Int) : Sp(need()) { init { need() } }
class D3 @`Suppress`("ProtoLayoutMinSchema") constructor(n: Int) : Sp(need()) { init { need() } }
class D4 @Suppress("ProtoLayout${"Min"}Schema") constructor(n: Int) : Sp(need()) { init { need() } }
class D5(n: Int) : Sp(need()) { @Hush("ProtoLayoutMinSchema") constructor() : this(need()) { need() } }
class D6 @Hush("ProtoLayoutPrimaryLayoutResponsive") constructor(d: DeviceParameters) { init { Builder(d) } }
