package test.alias

import android.annotation.SuppressLint as Quiet
import android.annotation.TargetApi as Tgt
import android.os.Build as B
import android.os.Build.VERSION as V
import android.os.Build.VERSION.SDK_INT as LEVEL
import android.os.Build.VERSION_CODES as Codes
import android.os.Build.VERSION_CODES.TIRAMISU as T13
import androidx.annotation.ChecksSdkIntAtLeast as Checks
import androidx.annotation.RequiresApi as Req
import androidx.wear.protolayout.expression.RequiresSchemaVersion as Schema
import kotlin.Suppress as Hush
import kotlin.jvm.JvmField as Fld
import kotlin.jvm.JvmInline as Inl
import kotlin.jvm.JvmOverloads as Over
import kotlin.jvm.JvmSynthetic as Syn
import kotlin.system.exitProcess as quit

typealias ReqAlias = androidx.annotation.RequiresApi

typealias SchemaAlias = androidx.wear.protolayout.expression.RequiresSchemaVersion

typealias Never = Nothing

typealias Bld = android.os.Build.VERSION

@Schema(major = 1, minor = 200)
fun need() = 1

@SchemaAlias(major = 1, minor = 200)
fun needAlias() = 1

fun never(): Never = throw Exception()

@Req(33) fun a1() = need()

@ReqAlias(33) fun a2() = need()

@Tgt(33) fun a3() = need()

@Quiet("ProtoLayoutMinSchema") fun a4() = need()

@Hush("ProtoLayoutMinSchema") fun a5() = need()

@SchemaAlias(major = 1, minor = 200) fun a6() = need()

@Checks(api = 33) fun ok() = LEVEL >= 33

fun a7() {
    if (B.VERSION.SDK_INT >= 33) need()
    if (V.SDK_INT >= 33) need()
    if (LEVEL >= 33) need()
    if (LEVEL >= T13) need()
    if (LEVEL >= Codes.TIRAMISU) need()
    if (B.VERSION.SDK_INT >= B.VERSION_CODES.TIRAMISU) need()
    if (Bld.SDK_INT >= 33) need()
    if (ok()) need()
    if (LEVEL >= 24) need()
    if (Bld.SDK_INT >= 24) need()
}

fun a8() {
    if (LEVEL < 33) return
    need()
}

fun a9() {
    if (V.SDK_INT < 33) quit(1)
    need()
}

fun a10() {
    if (V.SDK_INT < 33) never()
    need()
}

fun a11() {
    if (Bld.SDK_INT < 33) return
    need()
}

open class Sup(n: Int)

class O1 @Over constructor(val n: Int = 1) : Sup(need()) { init { need() } }

class O2 @Req(33) constructor(val n: Int = 1) : Sup(need()) { init { need() } }

@Inl value class Vl(val n: Int) { fun f() = need() }

class O3(val v: Vl = Vl(1)) : Sup(need()) { init { need() } }

class O4(@Fld val v: Int = need()) { @Syn fun f() = need() }

class O5 @JvmOverloads constructor(val n: Int = 1) : Sup(need()) { init { need() } }

class O6 { companion object { @Syn @JvmStatic fun f() = need(); @JvmStatic @get:Syn val v get() = need() } }
