package keywords

class `int` { class `x-y` }
class `new`
class `été`
class `fun`
class `default`
class `in`
class `null`
class `a_b` { class `$` ; class `1a`; class _x; class `_` }
class object_ { companion object `new` }
class U1 {
    fun a01() { `int`::class.java.getMethod("a01"); `int`.`x-y`::class.java.getMethod("a01b") }
    fun a02() { `new`::class.java.getMethod("a02") }
    fun a03() { `été`::class.java.getMethod("a03") }
    fun a04() { `fun`::class.java.getMethod("a04") }
    fun a05() { `default`::class.java.getMethod("a05") }
    fun a06() { `in`::class.java.getMethod("a06") }
    fun a07() { `null`::class.java.getMethod("a07") }
    fun a08() { a_b.`$`::class.java.getMethod("a08"); a_b.`1a`::class.java.getMethod("a08b"); a_b._x::class.java.getMethod("a08c") }
    fun a09(c: Class<`new`>) { c.getMethod("a09") }
    fun a10() { `in`.default.Q::class.java.getMethod("a10") }
    fun a11() { new.Q::class.java.getMethod("a11") }
    fun a12(c: Class<`été`>) { c.getMethod("a12") }
    fun a13(c: `new`) { c.javaClass.getMethod("a13") }
    fun a14(c: Class<new.Q>) { c.getMethod("a14") }
}
