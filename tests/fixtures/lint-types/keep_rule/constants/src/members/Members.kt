package members

import java.lang.reflect.Method
class Foo { fun x() {} }
const val YES = true
class M {
    private val c = Foo::class.java
    fun c01() { c.getMethod(if (YES) "c01" else "c01b") }
    fun c02() { val n = "c02"; if (n != "") c.getMethod(n) }
    fun c03() { val n = "c03"; if (n != "") c.getMethod(n).invoke(null) }
    fun c04() { c.getMethod(arrayOf("c04")[0]) }
    fun c05() { listOf("c05", "c05b").forEach { c.getMethod(it) } }
    fun c06() { for (n in listOf("c06", "c06b")) c.getMethod(n) }
    fun c07() { val n = "c07"; val m = if (n == "") null else c.getMethod(n); m?.invoke(null) }
    fun c08(n: String = "c08") { c.getMethod(n) }
    fun c09() { c.declaredMethods.first { it.name == if (YES) "c09" else "c09b" } }
    fun c10() { val n = "c10"; if (n != "") c.declaredMethods.first { it.name == n } }
    fun c11() { c.getMethod("get" + "C11") }
    fun c12() { val p = "C12"; c.getMethod("get$p") }
    fun c13() { val p = "C13"; c.getMethod("get${p.lowercase()}") }
    fun c14() { val p = "C14"; c.getMethod("get".plus(p)) }
    fun c15() { c.getMethod(Foo::x.name) }
    fun c16() { c.getMethod("c16".also { }) }
    fun c17() { c.getMethod(Names.A.id) }
    fun c18() { c.getMethod(Names.A.name) }
    fun c19() { c.getMethod(Names.A.toString()) }
    fun c20() { var n = "c20"; n = "c20b"; c.getMethod(n) }
    fun c21() { val n = 1; c.getMethod("c21$n") }
    fun c22() { c.getField("c22" as String) }
    fun c23() { val n: String? = "c23"; if (n != null) { c.getMethod(n) } }
    fun c24() { val n: String? = "c24"; n?.let { c.getMethod(it) } }
    fun c25() { val n: String? = "c25"; if (n != null && n.length > 2) { val m = c.getMethod(n); m.invoke(null) } }
}
enum class Names(val id: String) { A("c17") }
