package d7s

import d7.*

@Suppress(SUP) fun s1() { c7() }
@Sup("DEPRECATION") fun s2() { c7() }
@Suppress(d7.SUP) fun s3(x: C7?) { c7() }
@Ann(OTHER) fun annConst() { c7() }
@Ann("DEPRECATION") fun annLit() { c7() }
@Suppress(OTHER) fun supOther() { c7() }
@Suppress("DEPRECATION") fun esc() { c7() }
@Suppress(names = ["DEPRECATION"]) fun named() { c7() }
@Suppress("UNUSED", "DEPRECATION") fun two() { c7() }
fun local() {
    @Suppress(SUP) val x = c7()
    val y = @Suppress(SUP) c7()
    val z = @Sup("DEPRECATION") c7()
    c7()
}
fun plain() { c7() }
