package test

import android.annotation.SuppressLint
import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder

private const val ID = "ProtoLayoutMinSchema"
private const val RID = "ProtoLayoutPrimaryLayoutResponsive"
object Ids { const val MIN = "ProtoLayoutMinSchema"; const val LINT = "lint:"; val V = "ProtoLayoutMinSchema" }

@RequiresSchemaVersion(major = 1, minor = 200)
fun need() = 1

@Suppress(ID) fun a1() = need()
@Suppress(Ids.MIN) fun a2() = need()
@SuppressLint(ID) fun a3() = need()
@SuppressLint(Ids.MIN, "NewApi") fun a4() = need()
@Suppress("ProtoLayout" + "MinSchema") fun a5() = need()
@Suppress("ProtoLayout${"Min"}Schema") fun a6() = need()
@Suppress("""ProtoLayoutMinSchema""") fun a7() = need()
@Suppress(names = ["ProtoLayoutMinSchema"]) fun a8() = need()
@Suppress(names = arrayOf("ProtoLayoutMinSchema")) fun a9() = need()
@Suppress(*["ProtoLayoutMinSchema"]) fun a10() = need()
@Suppress(*arrayOf(ID)) fun a11() = need()
@SuppressLint(value = ["ProtoLayoutMinSchema"]) fun a12() = need()
@SuppressLint(value = [ID]) fun a13() = need()
@Suppress("lint:ProtoLayoutMinSchema") fun a14() = need()
@Suppress("AndroidLintProtoLayoutMinSchema") fun a15() = need()
@Suppress("protolayoutminschema") fun a16() = need()
@Suppress("ALL") fun a17() = need()
@Suppress("Correctness") fun a18() = need()
@SuppressLint("ProtoLayoutMinSchema,NewApi") fun a19() = need()
@SuppressLint(" ProtoLayoutMinSchema ") fun a20() = need()
@SuppressWarnings("ProtoLayoutMinSchema") fun a21() = need()
@SuppressWarnings(ID) fun a22() = need()
@Suppress("ProtoLayoutMinSchema\u0020") fun a23() = need()
@Suppress("Proto\u004cayoutMinSchema") fun a24() = need()
@Suppress(Ids.LINT + Ids.MIN) fun a25() = need()
@Suppress("ProtoLayoutMinSchem") fun a26() = need()
@Suppress(ID, "x") class A27 { fun f() = need(); val v = need(); companion object { val w = need() } }
@Suppress(ID) val a28 = need()
@get:Suppress(ID) val a29 get() = need()
@Suppress(ID) val a30 get() = need()
@Suppress(ID) val a30b by lazy { need() }
class A31 @Suppress(ID) constructor(n: Int) { init { need() } }
class A32(@Suppress(ID) val n: Int = need(), @Suppress(ID) m: Int = need())
fun a33() { @Suppress(ID) need(); @Suppress(ID) val x = need(); val y = @Suppress(ID) need(); @Suppress(ID) if (x > y) need(); @Suppress(ID) { need() } }
enum class A34 { @Suppress(ID) X { override fun f() = need() }, Y { @Suppress(ID) override fun f() = need() }; abstract fun f(): Int }
fun a35(@Suppress(ID) a: Int = need()) = a
typealias Sup = Suppress
@Sup("ProtoLayoutMinSchema") fun a36() = need()
@[Suppress(ID)] fun a37() = need()
@[Suppress("ProtoLayoutMinSchema") Deprecated("x")] fun a38() = need()
@Suppress(ID.toString()) fun a39() = need()
@field:Suppress(ID) val a40 = need()
@set:Suppress("ProtoLayoutMinSchema") var a41 = 1; get() = need(); set(v) { field = need() }
@Suppress(("ProtoLayoutMinSchema")) fun a42() = need()
@Suppress(RID) fun b1(d: DeviceParameters) = Builder(d)
@SuppressLint(RID) fun b2(d: DeviceParameters) = Builder(d)
@Suppress("ProtoLayoutPrimaryLayout" + "Responsive") fun b3(d: DeviceParameters) = Builder(d)
fun b4(d: DeviceParameters) { @Suppress(RID) Builder(d); @Suppress(RID) val x = Builder(d); @Suppress("x") x.build() }
