package test.pkg.positions

import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController

class Mut(var e: NavBackStackEntry?, val list: MutableList<Any?>, val map: MutableMap<String, Any?>)
operator fun NavBackStackEntry.plus(o: NavBackStackEntry) = this
operator fun NavBackStackEntry.unaryMinus() = this
operator fun NavBackStackEntry.contains(o: Any?) = true
operator fun NavBackStackEntry.component1() = 1
operator fun NavBackStackEntry.component2() = 2
operator fun NavBackStackEntry.get(i: Any?) = this
operator fun NavBackStackEntry.compareTo(o: NavBackStackEntry) = 1
operator fun NavBackStackEntry.iterator() = listOf(1).iterator()
operator fun NavBackStackEntry.getValue(t: Any?, p: Any?) = 1
operator fun NavBackStackEntry.invoke() = 1
infix fun NavBackStackEntry.zip(o: Any?) = this

@Composable
fun All(n: NavController, m: Mut, x: Any?, c: Boolean): Any? {
    when (x) {
        is String if n.getBackStackEntry("1").id == "" -> n.getBackStackEntry("2")
        n.getBackStackEntry("3") -> 1
        in n.getBackStackEntry("4") -> 1
        !in listOf(n.getBackStackEntry("5")) -> 1
        else if n.getBackStackEntry("6").id == "" -> 1
        else -> { n.getBackStackEntry("7") }
    }
    when { n.getBackStackEntry("8").id == "" -> 1; n.getBackStackEntry("9").id == "a" || n.getBackStackEntry("10").id == "a" -> 1 }
    m.e = n.getBackStackEntry("11")
    m.list[0] = n.getBackStackEntry("12")
    m.list += n.getBackStackEntry("13")
    m.map["a"] = n.getBackStackEntry("14")
    m.map[n.getBackStackEntry("15").id] = 1
    n.getBackStackEntry("16")[0]
    n.getBackStackEntry("17") + n.getBackStackEntry("18")
    -n.getBackStackEntry("19")
    !(n.getBackStackEntry("20").id == "")
    n.getBackStackEntry("21") is Any
    n.getBackStackEntry("22") as Any
    n.getBackStackEntry("23") as? Any
    n.getBackStackEntry("24")!!
    n.getBackStackEntry("25") in listOf(1)
    1 in n.getBackStackEntry("26")
    n.getBackStackEntry("27") < n.getBackStackEntry("28")
    n.getBackStackEntry("29") === n.getBackStackEntry("30")
    n.getBackStackEntry("31")::id
    n.getBackStackEntry("32")::class
    n.getBackStackEntry("33")()
    n.getBackStackEntry("34") zip n.getBackStackEntry("35")
    for ((a, b) in listOf(n.getBackStackEntry("36"))) n.getBackStackEntry("37")
    for (i in n.getBackStackEntry("38")) { }
    do { n.getBackStackEntry("39") } while (n.getBackStackEntry("40").id == "")
    val p by n.getBackStackEntry("41")
    val q: Any? = null ?: n.getBackStackEntry("42") ?: n.getBackStackEntry("43")
    val r = x ?: (n.getBackStackEntry("44") ?: n.getBackStackEntry("45"))
    val s = (x ?: n.getBackStackEntry("46")) ?: n.getBackStackEntry("47")
    x ?: n.getBackStackEntry("48").id.let { n.getBackStackEntry("49") }
    label@ for (i in 1..2) { n.getBackStackEntry("50"); break@label }
    @Suppress("x") n.getBackStackEntry("51")
    lab@ n.getBackStackEntry("52")
    val (t, u) = n.getBackStackEntry("53")
    val v = n.getBackStackEntry("54").let { (a, b) -> n.getBackStackEntry("55") }
    val w = """${n.getBackStackEntry("56")} $c ${"${n.getBackStackEntry("57")}"}"""
    n.getBackStackEntry("58").run { this@All; id }
    val y = object : Comparable<Int> { val z = n.getBackStackEntry("59"); val zz by n.getBackStackEntry("60"); override fun compareTo(other: Int) = 0 }
    val aa = if (c) { n.getBackStackEntry("61"); 1 } else if (n.getBackStackEntry("62").id == "") 2 else n.getBackStackEntry("63")
    val ab: Any; ab = n.getBackStackEntry("64")
    m.e?.also { n.getBackStackEntry("65") }?.let { n.getBackStackEntry("66") }
    listOf(1, 2).fold(n.getBackStackEntry("67")) { a, b -> n.getBackStackEntry("68") }
    val ac = arrayOf(1)[n.getBackStackEntry("69").id.length]
    require(n.getBackStackEntry("70").id == "") { n.getBackStackEntry("71") }
    val ad = run ret@{ return@ret n.getBackStackEntry("72") }
    val ae = run { return@run n.getBackStackEntry("73") }
    val af = with(n) { with(m) { getBackStackEntry("74") } }
    val ag = n.getBackStackEntry("75").id + n.getBackStackEntry("76").id + "a" + n.getBackStackEntry("77").id
    val ah = c && n.getBackStackEntry("78").id == "" || c
    var ai by remember { mutableStateOf<Any?>(null) }
    ai = n.getBackStackEntry("79")
    if (c) return n.getBackStackEntry("80")
    if (c) throw Exception(n.getBackStackEntry("81").id)
    try { } catch (e: Exception) { n.getBackStackEntry("82") } finally { n.getBackStackEntry("83") }
    typealias L = String
    class Local { @Composable fun f() = n.getBackStackEntry("84"); val g @Composable get() = n.getBackStackEntry("85"); fun h() = n.getBackStackEntry("86") }
    run(fun(): Any { return n.getBackStackEntry("87") })
    run(block = { n.getBackStackEntry("88") })
    run((({ n.getBackStackEntry("89") })))
    run(c@{ n.getBackStackEntry("90") })
    c.let(@Suppress("x") { n.getBackStackEntry("91") })
    val ak = remember { n.getBackStackEntry("92") } ?: remember { n.getBackStackEntry("93") }
    val al = (remember { n.getBackStackEntry("94") })
    val am = remember(x ?: n.getBackStackEntry("95")) { 1 }
    fun local(a: Any? = n.getBackStackEntry("96"), b: @Composable () -> Unit = { n.getBackStackEntry("97") }) { }
    return n.getBackStackEntry("98") ?: return n.getBackStackEntry("99")
}

enum class E(val n: NavController) {
    A(TODO()) { @Composable override fun f() { n.getBackStackEntry("1") } };
    @Composable abstract fun f()
}

interface Def { @Composable fun f(n: NavController) { n.getBackStackEntry("1") }; val g: NavBackStackEntry? @Composable get() = remember { null } }

object Obj {
    @JvmStatic @Composable fun f(n: NavController) { n.getBackStackEntry("1") }
    @Composable fun NavController.g() { getBackStackEntry("2") }
    val h: @Composable NavController.() -> Unit = { getBackStackEntry("3") }
    val i = object : Def { @Composable override fun f(n: NavController) { n.getBackStackEntry("4") } }
}

class Sec(val a: Any?) {
    constructor(n: NavController) : this(remember { n.getBackStackEntry("1") })
    var prop: Any? = null
        @Composable get() = remember(field) { null }
        set(value) { field = remember { (null as NavController).getBackStackEntry("2") } }
}
