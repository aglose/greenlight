package d7a

import d7.*
import kotlin.Suppress as Sx

@Sx("DEPRECATION") fun s4() { c7() }
@Sx("UNUSED") fun s5() { c7() }
@Sx(SUP) fun s6() { c7() }
fun local() {
    val z = @Sx("DEPRECATION") c7()
    c7()
}
