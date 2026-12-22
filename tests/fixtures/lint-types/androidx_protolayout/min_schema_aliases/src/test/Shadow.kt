package test.shadow

import androidx.wear.protolayout.expression.RequiresSchemaVersion

object Build { object VERSION { val SDK_INT = 1 } }

annotation class RequiresApi(val n: Int)

annotation class JvmOverloads

@RequiresSchemaVersion(major = 1, minor = 200)
fun need() = 1

fun s1() { if (Build.VERSION.SDK_INT >= 33) need() }

fun s2() { if (Build.VERSION.SDK_INT < 33) return; need() }

@RequiresApi(33) fun s3() = need()

open class Sup(n: Int)

class S4 @JvmOverloads constructor(val n: Int = 1) : Sup(need()) { init { need() } }

fun exitProcess(n: Int) = n

fun s5() { if (android.os.Build.VERSION.SDK_INT < 33) exitProcess(1); need() }

class Nothing

fun gone(): Nothing = Nothing()

fun s6() { if (android.os.Build.VERSION.SDK_INT < 33) gone(); need() }

fun return_() = 1

fun s7(SDK_INT: Int) { if (SDK_INT >= 33) need() }
