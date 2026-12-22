package test.silenced

import android.annotation.SuppressLint
import androidx.wear.protolayout.expression.RequiresSchemaVersion

@RequiresSchemaVersion(major = 1, minor = 200) fun need() = 1
open class Open(val n: Int)
class A @SuppressLint("ProtoLayoutMinSchema") constructor(val a: Int) { init { need() } }
class B @Suppress("ProtoLayoutMinSchema") constructor(val a: Int) : Open(need()) { val é = "é"; val b = need() }
class C @Suppress("unused") constructor(val a: Int) : Open(need()) { init { need() } }
@SuppressLint("ProtoLayoutMinSchema") class D constructor(val a: Int) : Open(need()) { init { need() } }
