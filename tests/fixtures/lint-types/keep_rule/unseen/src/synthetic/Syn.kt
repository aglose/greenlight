package synthetic

@get:JvmSynthetic val t01: Class<*> get() = Class.forName("a.b.T01")
val t02: Class<*> @JvmSynthetic get() = Class.forName("a.b.T02")
@get:Deprecated("x", level = DeprecationLevel.HIDDEN) val t03: Class<*> get() = Class.forName("a.b.T03")
@Deprecated("x", level = DeprecationLevel.HIDDEN) val t04: Class<*> get() = Class.forName("a.b.T04")
@get:JvmSynthetic val t05 = Class.forName("a.b.T05")
@field:JvmSynthetic val t06 = Class.forName("a.b.T06")
@JvmSynthetic val t07 = Class.forName("a.b.T07")
@Deprecated("x", level = DeprecationLevel.HIDDEN) val t08 = Class.forName("a.b.T08")
@get:JvmSynthetic internal val t09: Class<*> get() = Class.forName("a.b.T09")
@get:JvmSynthetic private val t10: Class<*> get() = Class.forName("a.b.T10")
@JvmSynthetic val t11: Class<*> get() = Class.forName("a.b.T11")
@get:JvmName("t") val t12: Class<*> get() = Class.forName("a.b.T12")
@get:JvmSynthetic @set:JvmSynthetic var t13: Class<*>
    get() = Class.forName("a.b.T13")
    set(v) { Class.forName("a.b.T13b") }
@set:JvmSynthetic var t14: Class<*>
    get() = Class.forName("a.b.T14")
    set(v) { Class.forName("a.b.T14b") }
@Deprecated("x", level = DeprecationLevel.WARNING) val t15: Class<*> get() = Class.forName("a.b.T15")
@SinceKotlin("99") fun t16() { Class.forName("a.b.T16") }
@PublishedApi internal fun t17() { Class.forName("a.b.T17") }
@Suppress("INVISIBLE") @kotlin.internal.InlineOnly inline fun t18() { Class.forName("a.b.T18") }

class M {
    @get:JvmSynthetic val u01: Class<*> get() = Class.forName("a.b.U01")
    @get:JvmSynthetic internal val u02: Class<*> get() = Class.forName("a.b.U02")
    @get:JvmSynthetic private val u03: Class<*> get() = Class.forName("a.b.U03")
    val u04: Class<*> @JvmSynthetic get() = Class.forName("a.b.U04")
    @JvmSynthetic fun u05() { Class.forName("a.b.U05") }
    @get:Deprecated("x", level = DeprecationLevel.HIDDEN) val u06: Class<*> get() = Class.forName("a.b.U06")
    @Deprecated("x", level = DeprecationLevel.HIDDEN) val u07: Class<*> get() = Class.forName("a.b.U07")
    @Deprecated("x", level = DeprecationLevel.HIDDEN) fun u08() { Class.forName("a.b.U08") }
    @get:JvmSynthetic val u09 = Class.forName("a.b.U09")
    @JvmSynthetic constructor() { Class.forName("a.b.U10") }
    @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor(x: Int) { Class.forName("a.b.U11") }
    companion object { @get:JvmSynthetic val u12: Class<*> get() = Class.forName("a.b.U12"); @JvmStatic val u13: Class<*> get() = Class.forName("a.b.U13"); @JvmStatic @JvmSynthetic fun u14() { Class.forName("a.b.U14") } }
    private val u15: Class<*> get() = Class.forName("a.b.U15")
    internal val u16: Class<*> get() = Class.forName("a.b.U16")
    protected val u17: Class<*> get() = Class.forName("a.b.U17")
}
@Deprecated("x", level = DeprecationLevel.HIDDEN) class Hid { fun f() { Class.forName("a.b.Hid") } }
class Hp @Deprecated("x", level = DeprecationLevel.HIDDEN) constructor() { init { Class.forName("a.b.Hp") } }
class Hq @JvmSynthetic constructor(val x: Int) { init { Class.forName("a.b.Hq") }; val y = Class.forName("a.b.Hq2") }
object Hr { @get:JvmSynthetic val v01: Class<*> get() = Class.forName("a.b.V01"); private val v02: Class<*> get() = Class.forName("a.b.V02"); val Int.v03: Class<*> get() = Class.forName("a.b.V03"); @get:JvmStatic val v04: Class<*> get() = Class.forName("a.b.V04") }
interface Hs { val v05: Class<*> @JvmSynthetic get() = Class.forName("a.b.V05"); private val v06: Class<*> get() = Class.forName("a.b.V06"); @get:JvmSynthetic val v07: Class<*> get() = Class.forName("a.b.V07"); @JvmDefault fun v08() { Class.forName("a.b.V08") } }
@JvmInline value class Ht(val x: Int) { init { Class.forName("a.b.V09") }; private fun v10() { Class.forName("a.b.V10") }; constructor(y: String) : this(1) { Class.forName("a.b.V11") }; override fun toString(): String { Class.forName("a.b.V12"); return "" }; companion object { val v13: Class<*> get() = Class.forName("a.b.V13") }; class Nn { val v14: Class<*> get() = Class.forName("a.b.V14") } }
class Hu(v: Ht) { constructor(v: Ht, x: Int) : this(v) { Class.forName("a.b.V15") }; init { Class.forName("a.b.V16") }; val v17: Class<*> get() = Class.forName("a.b.V17"); fun v18(h: Ht) { Class.forName("a.b.V18") }; val v19: Ht get() { Class.forName("a.b.V19"); return Ht(1) }; var v20: Ht get() { Class.forName("a.b.V20"); return Ht(1) } set(x) { Class.forName("a.b.V20b") }; fun v21(): Ht { Class.forName("a.b.V21"); return Ht(1) }; private val Ht.v22: Class<*> get() = Class.forName("a.b.V22") }
data class Hv(val x: Int) { constructor() : this(1); fun copy() { Class.forName("a.b.V23") } }
enum class Hw { A; val v24: Class<*> get() = Class.forName("a.b.V24"); companion object { init { Class.forName("a.b.V25") } } }
annotation class Hx { class Q { fun f() { Class.forName("a.b.V26") } } }
var v27: Class<*>? = null; private set(v) { Class.forName("a.b.V27") }
val v28: Ht get() { Class.forName("a.b.V28"); return Ht(1) }
fun v29(): Ht { Class.forName("a.b.V29"); return Ht(1) }
val Ht.v30: Class<*> get() = Class.forName("a.b.V30")
fun Result<Int>.v31() { Class.forName("a.b.V31") }
fun v32(x: UInt) { Class.forName("a.b.V32") }
context(s: String) fun v33() { Class.forName("a.b.V33") }
