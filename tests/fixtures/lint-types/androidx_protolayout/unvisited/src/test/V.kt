package test

import androidx.wear.protolayout.DeviceParametersBuilders.DeviceParameters
import androidx.wear.protolayout.expression.RequiresSchemaVersion
import androidx.wear.protolayout.material.layouts.PrimaryLayout.Builder

@RequiresSchemaVersion(major = 1, minor = 200) fun need() = 1
@RequiresSchemaVersion(major = 1, minor = 200) fun f0(): () -> Unit = {}
@RequiresSchemaVersion(major = 1, minor = 200) fun f1(): (Int) -> Int = { it }
@RequiresSchemaVersion(major = 1, minor = 200) fun f2(): () -> () -> Int = { { 1 } }
class H { @RequiresSchemaVersion(major = 1, minor = 200) fun m(): (Int) -> Int = { it }; @RequiresSchemaVersion(major = 1, minor = 200) fun h() = this; val v = { 1 }; @RequiresSchemaVersion(major = 1, minor = 200) operator fun invoke(n: Int) = this }

fun a(h: H, on: Boolean, l: List<() -> Int>) {
    f1()(need())
    h.m()(1)
    h.m()(need())
    h.h().m()(need())
    f2()()()
    (if (on) f0() else f0())()
    l[need()]()
    (l[need()])()
    h.h().v()
    (h.h().v)()
    h(1)
    h(1)(2)
    h(need())(need())
    H()(1)
    (f0() as () -> Unit)()
    f0()!!()
    l.map { it() + need() }
    { need() }.invoke()
    run { { need() }() }
    val x = f1()(1) + { a: Int -> need() }(need())
    val y = (fun(a: Int) = need())(1)
    (fun() { fun z() = need(); z() })()
    (l@{ need() })()
    (object : () -> Int { override fun invoke() = need() })()
    suspend { need() }
    f0().run { this() }
    h.h()?.m()?.invoke(1)
}

fun b(d: DeviceParameters) {
    { Builder(d) }()
    ({ Builder(d) })().setResponsiveContentInsetEnabled(true)
    val b = Builder(d)
    ({ b.setResponsiveContentInsetEnabled(true) })()
    val c = Builder(d).setResponsiveContentInsetEnabled(true)
    val e = Builder(d)
    e.setResponsiveContentInsetEnabled(true); { e.setResponsiveContentInsetEnabled(false) }()
    val f = Builder(d);
    { x: Builder -> x.setResponsiveContentInsetEnabled(true) }(f)
}
