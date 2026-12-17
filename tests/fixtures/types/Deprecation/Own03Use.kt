package u3b

import d3.*

fun direct() {
    val c = DepCls()
    val c2 = DepCls(1)
    val c3 = DepCls("x")
    val p = Par(1)
}
class UsesParam(val dc: DepCls) : DepCls(1) { constructor() : this(DepCls()) }
fun defaulted(x: DepCls = DepCls()) {}
fun <T : DepCls> gen(t: T) {}
class ParSub : Par(1)
