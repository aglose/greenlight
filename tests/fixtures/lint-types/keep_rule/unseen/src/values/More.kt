package values

import java.lang.reflect.Field
import java.lang.reflect.Method
import java.lang.reflect.Constructor

class Foo { fun x() {} ; var fields = 1 }

class W1 {
    fun w01() { Class.forName("a.b.C${4L.toInt()}") }
    fun w02() { Class.forName("a.b.C" + "x".length) }
    fun w03() { Class.forName("a.b.C" + "xy"[1]) }
    fun w04() { Class.forName("a.b.C" + "xy".get(1)) }
    fun w05() { Class.forName("a.b.C" + 1.plus(2)) }
    fun w06() { Class.forName("a.b.C" + 1.inc()) }
    fun w07() { Class.forName("a.b.C" + 5.rem(2)) }
    fun w08() { Class.forName("a.b.C" + (1 shl 2)) }
    fun w09() { Class.forName("a.b.C" + 1.unaryMinus()) }
    fun w10() { Class.forName("a.b.C" + "x"!!) }
    fun w11() { Class.forName("a.b.C" + !true) }
    fun w12() { Class.forName("a.b.C" + (1 == 1)) }
    fun w13() { Class.forName("a.b.C" + true.not()) }
    fun w14() { Class.forName("a.b.C" + "x".compareTo("y")) }
    fun w15() { Class.forName("a.b.C" + "x".equals("y")) }
    fun w16() { Class.forName("a.b.C" + 'x'.code) }
    fun w17() { Class.forName("a.b.C" + 65.toChar()) }
    fun w18() { Class.forName("a.b.C" + 1u) }
    fun w19() { Class.forName("a.b.C" + "x".trim()) }
    fun w20() { Class.forName("a.b.C" + "x".uppercase()) }
    fun w21() { Class.forName(StringBuilder("a.b.C").append("x").toString()) }
    fun w22() { Class.forName("a.b.C".replace('C', 'D')) }
    fun w23() { Class.forName("a.b.C" + (true and false)) }
    fun w24() { Class.forName("a.b.C" + 7.mod(4) + 7.floorDiv(2)) }
    fun w25() { Class.forName("a.b.%s".format("X")) }
    fun w26() { Class.forName(String.format("a.b.%s", "X")) }
    fun w27() { Class.forName(W1::class.java.name) }
    fun w28() { Class.forName(W1::class.simpleName!!) }
    fun w29() { Class.forName(W1::class.qualifiedName) }
    fun w30() { Class.forName("a.b.C" + W1::class.java) }
    fun w31() { Class.forName("a.b." + ::w31.name) }
    fun w32() { Class.forName("a.b." + W1::w31.name) }
    fun w33() { Class.forName("a.b.${"X" + "Y"}") }
    fun w34() { Class.forName("a.b.${if (true) "X" else "Y"}") }
    fun w35() { Class.forName("a.b." + if (true) "X" else "Y") }
    fun w36() { Class.forName("a.b." + (if (true) "X" else "Y") + 3) }
    fun w37() { val x = "X"; Class.forName("a.b." + x + ".Y") }
    fun w38() { val x = "X"; Class.forName("a.b.$x.Y${"3"}") }
    fun w39() { val x = 'X'; Class.forName("a.b.$x") }
    fun w40() { val x = 'X'; Class.forName("a.b." + x + 'Z') }
    fun w41() { val x = 'a' + 1; Class.forName("a.b." + x) }
    fun w42() { val x = "a.b.W42" ; val y = x; val z = y; Class.forName(z) }
    fun w43() { var x = "a.b.W43" ; Class.forName(x) }
    fun w44() { var x = "a.b.W44" ; if (x.isEmpty()) x = "q"; Class.forName(x) }
    fun w45() { val x = "a.b.W45"; run { Class.forName(x) } }
    fun w46() { val x = "a.b.W46"; if (x.length > 3) Class.forName(x) }
    fun w47() { val x = "a.b.W47"; val y = x; if (y.length > 3) Class.forName(x) }
    fun w48() { val x = "a.b.W48"; while (x.length > 3) Class.forName(x) }
    fun w49() { val x = "a.b.W49"; when { x.length > 3 -> Class.forName(x) } }
    fun w50() { val x = "a.b.W50"; when (x) { "a" -> Class.forName(x); else -> Class.forName(x) } }
    fun w51() { val x: String = "a.b.W51"; val r = if (x == "") null else Class.forName(x) }
    fun w52() { val x = "a.b.W52"; x.length > 3 && Class.forName(x) != null }
    fun w53() { val x = "a.b.W53"; x.takeIf { it.length > 2 }?.let { Class.forName(it) } }
    fun w54() { for (x in listOf("a.b.W54")) Class.forName(x) }
    fun w55() { listOf("a.b.W55").forEach { Class.forName(it) } }
    fun w56() { listOf("a.b.W56").forEach { x -> Class.forName(x) } }
    fun w57(x: String) { try { Class.forName(x) } catch (e: Exception) { Class.forName("a.b.W57") } finally { Class.forName("a.b.W57f") } }
    fun w58(x: String?) { Class.forName(x ?: "a.b.W58") }
    fun w59(x: String?) { Class.forName(x ?: return) }
    fun w60(x: String = "a.b.W60") { Class.forName(x) }
    fun w61(x: String = "a.b.W61") { if (x.isNotEmpty()) Class.forName(x) }
    fun w62(vararg x: String) { x.forEach { Class.forName(it) }; Class.forName(x[0]); Class.forName(x.first()) }
    fun w63() { val (a, b) = "a.b.W63" to "x"; Class.forName(a) }
    fun w64() { val x by lazy { "a.b.W64" }; Class.forName(x) }
    fun w65() { val x = run { "a.b.W65" }; Class.forName(x) }
    fun w66() { Class.forName(buildString { append("a.b.W66") }) }
    fun w67() { Class.forName(NAMES[0]); Class.forName(MAP["x"]!!); Class.forName(MAP["x"]) }
    fun w68() { Class.forName(System.getProperty("x")); Class.forName(System.getProperty("x")!!) }
    fun w69() { val x: String; x = "a.b.W69"; Class.forName(x) }
    companion object { val NAMES = arrayOf("a.b.N0"); val MAP = mapOf("x" to "a.b.M0") }
}
