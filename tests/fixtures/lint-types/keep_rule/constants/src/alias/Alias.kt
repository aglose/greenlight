package alias

import decl.getMethod as gm
import decl.renamed
import decl.Has
import java.lang.Class as JClass
import java.lang.Class.forName
import java.lang.Class.forName as load

class Foo

class Al {
    fun d01() { Class.forName("a.b.D01"); gm("x") }
    fun d02() { Class.forName("a.b.D02"); renamed("x") }
    fun d03() { JClass.forName("a.b.D03") }
    fun d04() { forName("a.b.D04") }
    fun d05() { load("a.b.D05") }
    fun d06() { java.lang.Class.forName("a.b.D06") }
    fun d07(h: Has) { Class.forName("a.b.D07"); h.other() }
    fun d08(h: Has) { Class.forName("a.b.D08"); h.jn }
    fun d09() { `forName`("a.b.D09") }
    fun d10() { Class.`forName`("a.b.D10") }
    fun d11() { Class . forName ( "a.b.D11" ) }
    fun d12() { Class
        .forName(
            "a.b.D12") }
    fun d13() { Class/* c */.forName("a.b.D13") }
    fun d14() { kotlin.run { Class.forName("a.b.D14") } }
    fun d15(h: Has) { Class.forName("a.b.D15"); h.fields }
    fun d16(h: Has) { Class.forName("a.b.D16"); h.ext() }
    fun d17() { val s = "é 漢字 😀"; Class.forName("a.b.D17") }
    fun d18() { /* 😀 */ Foo::class.java.getMethod("d18") }
    fun d19() { Class.forName("a.b.D19", true, null); }
    fun d20() { listOf("a.b.D20").map(Class<*>::forName) }
    fun d21() { listOf("a.b.D21").map(::forName) }
    fun d22() { Foo::class.java.`getMethod`("d22") }
}
