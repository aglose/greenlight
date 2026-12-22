package test.pkg.classes

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController

open class Base(val a: Any?) { open val b: Any? = null; open fun f(x: Any? = null) {} }
interface Face { val c: Any? }
fun face(a: Any?): Face = object : Face { override val c = a }
fun many(vararg a: Any?) {}
operator fun Any.plusAssign(o: NavBackStackEntry) {}
operator fun NavBackStackEntry.inc() = this
operator fun NavBackStackEntry.rangeTo(o: NavBackStackEntry) = listOf(1)
operator fun NavBackStackEntry.set(i: Any?, j: Any?) {}
operator fun NavBackStackEntry.get(i: Any?) = 1
annotation class Ann(val a: String)

@Composable
fun Local(n: NavController, x: Any?, m: MutableMap<String, Int>) {
    val a = object : Base(n.getBackStackEntry("1")) { }
    val b = object : Face by face(n.getBackStackEntry("2")) { }
    val c = object : Base(remember { n.getBackStackEntry("3") }), Face by face(remember { n.getBackStackEntry("4") }) {
        init { n.getBackStackEntry("5") }
        val d = remember { n.getBackStackEntry("6") }
        val e by lazy { n.getBackStackEntry("7") }
        override val b get() = n.getBackStackEntry("8")
        override fun f(x: Any?) { n.getBackStackEntry("9") }
        @Composable fun g(x: Any? = n.getBackStackEntry("10")) { n.getBackStackEntry("11") }
        val h = object { val i = n.getBackStackEntry("12") }
    }
    class L(val n: NavController, val p: Any? = n.getBackStackEntry("13")) : Base(n.getBackStackEntry("14")), Face by face(n.getBackStackEntry("15")) {
        init { n.getBackStackEntry("16") }
        constructor(n: NavController, i: Int) : this(n, n.getBackStackEntry("17")) { n.getBackStackEntry("18") }
        val q = n.getBackStackEntry("19")
        inner class M { val r = n.getBackStackEntry("20") }
    }
    data object O { val s = (null as NavController?)?.getBackStackEntry("21") }
    many(*arrayOf(n.getBackStackEntry("22")))
    many(a = arrayOf(n.getBackStackEntry("23")))
    m["a" + n.getBackStackEntry("24").id] = 1
    m[n.getBackStackEntry("25").id] = m[n.getBackStackEntry("26").id]!! + 1
    x!! += n.getBackStackEntry("27")
    n.getBackStackEntry("28")[1] = n.getBackStackEntry("29")
    n.getBackStackEntry("30")[n.getBackStackEntry("31")]
    for (i in n.getBackStackEntry("32")..n.getBackStackEntry("33")) { }
    while (n.getBackStackEntry("34").id == "a") { n.getBackStackEntry("35"); continue }
    when (val e = n.getBackStackEntry("36")) { is NavBackStackEntry -> e; else -> n.getBackStackEntry("37") }
    when (n.getBackStackEntry("38").id) { "a", n.getBackStackEntry("39").id -> 1; in listOf(n.getBackStackEntry("40").id) -> 2 }
    val f: Any? get() = n.getBackStackEntry("41")
    val g by lazy { n.getBackStackEntry("42") }
    val h by remember { lazy { n.getBackStackEntry("43") } }
    fun i(): Any? { return n.getBackStackEntry("44") }
    fun j() = n.getBackStackEntry("45")
    @Composable fun k() = n.getBackStackEntry("46")
    val l = @Composable fun() { n.getBackStackEntry("47") }
    val o = fun() { n.getBackStackEntry("48") }
    val p: @Composable () -> Unit = fun() { n.getBackStackEntry("49") }
    val q = @Composable { n.getBackStackEntry("50") }
    var r: @Composable () -> Unit = { n.getBackStackEntry("51") }
    r = { n.getBackStackEntry("52") }
    if (x == null) { fun s() { n.getBackStackEntry("53") } } else n.getBackStackEntry("54")
    (n.getBackStackEntry("55") as Any).toString()
    (((n))).getBackStackEntry("56")
    (n as NavController?)?.getBackStackEntry("57")
    n.run { this.getBackStackEntry("58"); this@run.getBackStackEntry("59") }
    n /* c */ . /* d */ getBackStackEntry /* e */ ("60")
    n
        .also { }
        ?.getBackStackEntry(
            "61"
        )
    n.`getBackStackEntry`("62")
    try { throw IllegalStateException(n.getBackStackEntry("63").id) } catch (e: Exception) { }
    return Unit.also { n.getBackStackEntry("64") }
}

class Holder(val n: NavController) : Base(n.getBackStackEntry("1")) {
    init { n.getBackStackEntry("2") }
    val a = n.getBackStackEntry("3")
    val b: @Composable () -> Unit = { n.getBackStackEntry("4") }
    val c: (@Composable () -> Unit)? = if (n != null) { { n.getBackStackEntry("5") } } else null
    val d = listOf<@Composable () -> Unit>({ n.getBackStackEntry("6") })
    val e: List<@Composable () -> Unit> = listOf({ n.getBackStackEntry("7") })
    val f: Map<String, @Composable () -> Unit> = mapOf("a" to { n.getBackStackEntry("8") })
    val g: @Composable () -> Unit get() = { n.getBackStackEntry("9") }
    fun h(): @Composable () -> Unit = { n.getBackStackEntry("10") }
    fun i(): @Composable () -> Unit { return { n.getBackStackEntry("11") } }
    fun j(content: @Composable () -> Unit = { n.getBackStackEntry("12") }) { }
    @Composable fun k(content: () -> Unit = { n.getBackStackEntry("13") }, x: Any? = remember { n.getBackStackEntry("14") }) { }
    lateinit var l: @Composable () -> Unit
    fun m() { l = { n.getBackStackEntry("15") }; l = @Composable { n.getBackStackEntry("16") } }
    @Composable operator fun invoke() { n.getBackStackEntry("17") }
    var o: Any?
        @Composable get() { return n.getBackStackEntry("18") }
        set(value) { n.getBackStackEntry("19") }
    companion object { @Composable fun p(n: NavController) = n.getBackStackEntry("20") }
}

fun interface Slot { @Composable fun Content(n: NavController) }
fun takeSlot(s: Slot) {}
fun slots(n: NavController) {
    takeSlot { it.getBackStackEntry("1") }
    takeSlot(Slot { it.getBackStackEntry("2") })
    val a = Slot { it.getBackStackEntry("3") }
    val b: Slot = Slot { x -> x.getBackStackEntry("4") }
    takeSlot(object : Slot { @Composable override fun Content(n: NavController) { n.getBackStackEntry("5") } })
}
