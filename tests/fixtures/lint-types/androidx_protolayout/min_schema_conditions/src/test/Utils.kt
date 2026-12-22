package test.util

import android.os.Build
import androidx.annotation.ChecksSdkIntAtLeast

fun atLeast(n: Int, f: () -> Unit) { if (Build.VERSION.SDK_INT >= n) f() }

fun onT(f: () -> Unit) { if (Build.VERSION.SDK_INT >= 33) f() }

fun isAtLeastT() = Build.VERSION.SDK_INT >= 33

fun supported() = Build.VERSION.SDK_INT >= 33

@ChecksSdkIntAtLeast(api = 33) fun annotated() = true

val flagT = Build.VERSION.SDK_INT >= 33

class Runner(f: () -> Unit) { init { if (Build.VERSION.SDK_INT >= 33) f() } }

open class OpenRunner(f: () -> Unit) { init { if (Build.VERSION.SDK_INT >= 33) f() } }

class Later { constructor(f: () -> Unit) { if (Build.VERSION.SDK_INT >= 33) f() } }

typealias RunnerAlias = Runner

const val ON = true
const val OFF = false
const val LEVEL = 1
const val NAME = "wear"

object Flags { const val OFF = false; val off = false; const val ON = true }
