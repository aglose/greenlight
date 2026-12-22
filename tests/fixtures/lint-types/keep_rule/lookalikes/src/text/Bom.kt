package text

class Bom {
	fun a01() { val é = "😀"; Class.forName("a.b.É") }
	fun a02() { /* 😀 */ Class.forName("a.b.A02").getMethod("漢").invoke(null) }
	fun `a 03`() { Foo::class.java.getMethod("a 03") }
	fun a04() { Class.forName("a.b.A-04") }
	fun a05() { Class.forName("a b") }
	fun a06() { Class.forName("") }
	fun a07() { Class.forName("null") }
	fun a08() { Class.forName("?") }
	fun a09() { Class.forName("[I") }
	fun a10() { Class.forName("a.b.C`x") }
}
