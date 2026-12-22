package shadow

class Class<T>(val name: String) { fun getMethod(s: String) = s; companion object { fun forName(s: String) = Class<Any>(s) }; val methods = 1 }
class C1 {
    fun c01() { Class.forName("a.b.C01").getMethod("c01") }
    fun c02() { java.lang.Class.forName("a.b.C02").getMethod("c02") }
    fun c03(c: Class<String>) { c.getMethod("c03"); c.methods }
    fun c04(c: java.lang.Class<C1>) { c.getMethod("c04"); c.methods }
    fun c05() { C1::class.java.getMethod("c05") }
}
