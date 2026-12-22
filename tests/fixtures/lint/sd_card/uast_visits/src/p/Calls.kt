package v

import androidx.compose.remote.creation.compose.text.RemoteTextStyle

class Box { val f: (Any?) -> Any? = { it }; fun g(a: Any? = null): (Any?) -> Any? = { it }; operator fun invoke(a: Any?): Box = this; val box: Box get() = this }

fun of(a: Any?): (Any?) -> Any? = { a }

fun box(a: Any? = null) = Box()

fun args(box: Box, list: List<Box>) {
    of("/sdcard/a1")("/sdcard/a2")

    (of("/sdcard/b1"))("/sdcard/b2")

    ({ a: Any -> a })("/sdcard/c")

    box.g("/sdcard/d1")("/sdcard/d2")

    box("/sdcard/e1")("/sdcard/e2")("/sdcard/e3")

    box.g("/sdcard/f1").invoke("/sdcard/f2")

    list.first { it == "/sdcard/g1" }("/sdcard/g2")

    list.map { box("/sdcard/h1") }.first()("/sdcard/h2")

    box("/sdcard/i1").box("/sdcard/i2")

    box("/sdcard/j1").box("/sdcard/j2").box("/sdcard/j3")

    (box("/sdcard/k1").box)("/sdcard/k2")

    list[0]("/sdcard/l")

    list["/sdcard/m1".length]("/sdcard/m2")

    box?.g("/sdcard/n1")?.invoke("/sdcard/n2")

    box("/sdcard/o1")?.g("/sdcard/o2")("/sdcard/o3")

    box!!("/sdcard/p")

    (box)("/sdcard/q")

    of("/sdcard/r1").also { it }("/sdcard/r2")

    box("/sdcard/s1") { "/sdcard/s2" }

    of { "/sdcard/t1" }("/sdcard/t2")

    val x = box("/sdcard/u1").g("/sdcard/u2")("/sdcard/u3").toString() + "/sdcard/u4"

    if ((of("/sdcard/v1"))("/sdcard/v2") == null) return

    this_("/sdcard/w1")("/sdcard/w2") { "/sdcard/w3" }
}

fun this_(a: Any?): (Any?, () -> Any?) -> Unit = { _, _ -> }
fun box(a: Any?, b: () -> Any?) = Box()

class More {
    val p = of("/sdcard/A1")("/sdcard/A2")
    val q by lazy { of("/sdcard/B1")("/sdcard/B2") }
    init { of("/sdcard/C1")("/sdcard/C2") }
    fun d(a: Any? = of("/sdcard/D1")("/sdcard/D2")) = of("/sdcard/E1")("/sdcard/E2")
}

fun whens(any: Any?) = when (any) {
    is String if any == "/sdcard/1" -> "/sdcard/2"
    "/sdcard/3", "/sdcard/4" -> "/sdcard/5"
    in listOf("/sdcard/6") -> "/sdcard/7"
    !in listOf("/sdcard/8") if any == "/sdcard/9" && any != "/sdcard/10" -> { "/sdcard/11" }
    else if any == "/sdcard/12" -> "/sdcard/13"
    else -> "/sdcard/14"
}
