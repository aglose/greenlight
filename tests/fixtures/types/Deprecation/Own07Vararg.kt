package d7v

import d7.*

fun va1(vararg t: C7) {}
fun va2(vararg t: C7?) {}
fun va3(vararg t: G7<Int>) {}
fun va4(a: Int, vararg t: C7) {}
class VaC(vararg val t: C7)
class VaS { constructor(vararg t: C7) }
fun notVa(t: C7) {}
fun vaNested(vararg t: List<C7>) {}
fun vaArr(vararg t: Array<C7>) {}
fun vaFn(vararg t: (C7) -> Unit) {}
