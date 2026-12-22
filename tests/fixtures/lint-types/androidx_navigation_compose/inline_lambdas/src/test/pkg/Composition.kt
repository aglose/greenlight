package test.pkg.composition

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.movableContentOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.composable
import androidx.navigation.compose.dialog
import androidx.navigation.compose.navigation
import androidx.navigation.createGraph
import androidx.navigation.navOptions

typealias Content = @Composable () -> Unit
typealias Plain = () -> Unit
typealias EntryContent = @Composable (NavBackStackEntry) -> Unit

@Composable fun Slot(content: Content) { content() }
@Composable fun Maybe(content: (@Composable () -> Unit)?) {}
@Composable fun Two(first: @Composable () -> Unit = {}, second: () -> Unit = {}) {}
@Composable fun PlainSlot(content: Plain) {}
@Composable fun Vararg(vararg content: @Composable () -> Unit) {}
@Composable fun <T> Items(items: List<T>, content: @Composable (T) -> Unit) {}
@Composable inline fun InlineSlot(content: @Composable () -> Unit) { content() }
@Composable inline fun InlinePlain(content: () -> Unit) { content() }
inline fun inlinePlain(content: () -> Unit) { content() }
inline fun inlineComposable(content: @Composable () -> Unit) { }
inline fun inlineNo(noinline content: () -> Unit) { content() }
inline fun inlineCross(crossinline content: () -> Unit) { content() }
fun button(onClick: () -> Unit) {}
fun interface Click { fun click() }
fun interface Show { @Composable fun show() }
fun click(c: Click) {}
fun show(s: Show) {}
class Holder(val content: @Composable () -> Unit) { constructor(x: Int, content: () -> Unit) : this({}) }

val content: Content = { null!!.toString() }

@Composable
fun NavGraphBuilder.All(controller: NavHostController, entry: NavBackStackEntry) {
    Slot { controller.getBackStackEntry("1"); composable("1") { } }
    Maybe { controller.getBackStackEntry("2"); composable("2") { } }
    Two({ controller.getBackStackEntry("3") }) { controller.getBackStackEntry("4") }
    Two(second = { controller.getBackStackEntry("5") }) 
    Two(second = { controller.getBackStackEntry("6") }, first = { controller.getBackStackEntry("7") })
    PlainSlot { controller.getBackStackEntry("8") }
    Vararg({ controller.getBackStackEntry("9") }, { controller.getBackStackEntry("10") })
    Items(listOf(1)) { controller.getBackStackEntry("11") }
    InlineSlot { controller.getBackStackEntry("12") }
    InlinePlain { controller.getBackStackEntry("13") }
    inlinePlain { controller.getBackStackEntry("14") }
    inlineComposable { controller.getBackStackEntry("15") }
    inlineNo { controller.getBackStackEntry("16") }
    inlineCross { controller.getBackStackEntry("17") }
    button { controller.getBackStackEntry("18") }
    button(onClick = { controller.getBackStackEntry("19") })
    click { controller.getBackStackEntry("20") }
    click(Click { controller.getBackStackEntry("21") })
    show { controller.getBackStackEntry("22") }
    show(Show { controller.getBackStackEntry("23") })
    Holder { controller.getBackStackEntry("24") }
    Holder(1) { controller.getBackStackEntry("25") }
    val a: Content = { controller.getBackStackEntry("26") }
    val b: Plain = { controller.getBackStackEntry("27") }
    val c: (@Composable () -> Unit)? = { controller.getBackStackEntry("28") }
    var d: @Composable () -> Unit = { controller.getBackStackEntry("29") }
    d = { controller.getBackStackEntry("30") }
    val e = if (entry.id == "") { @Composable { controller.getBackStackEntry("31"); Unit } } else null
    val f = fun() { controller.getBackStackEntry("32") }
    val g = @Composable fun() { controller.getBackStackEntry("33") }
    val h: @Composable () -> Unit = fun() { controller.getBackStackEntry("34") }
    val i = movableContentOf { controller.getBackStackEntry("35") }
    val j = object : Show { @Composable override fun show() { controller.getBackStackEntry("36") } }
    val k = object : Click { override fun click() { controller.getBackStackEntry("37") } }
    val l = object : Click { init { controller.getBackStackEntry("38") } override fun click() { } }
    val m = object { val x get() = controller.getBackStackEntry("39"); val y @Composable get() = controller.getBackStackEntry("40") }
    val n = object { val x by lazy { controller.getBackStackEntry("41") } }
    key(controller.getBackStackEntry("42")) { controller.getBackStackEntry("43") }
    CompositionLocalProvider { controller.getBackStackEntry("44") }
    SideEffect { controller.getBackStackEntry("45") }
    val o = produceState(controller.getBackStackEntry("46")) { value = controller.getBackStackEntry("47") }
    val p = sequence { yield(controller.getBackStackEntry("48")) }
    val q = List(3) { controller.getBackStackEntry("49") }
    val r = Array(3) { controller.getBackStackEntry("50") }
    val s = listOf(1).map { controller.getBackStackEntry("51") }
    val t = listOf(1).asSequence().map { controller.getBackStackEntry("52") }
    val u = buildList { add(controller.getBackStackEntry("53")) }
    val v = runCatching { controller.getBackStackEntry("54") }.onFailure { controller.getBackStackEntry("55") }
    synchronized(this) { controller.getBackStackEntry("56") }
    entry.takeIf { controller.getBackStackEntry("57").id == "" }
    val w = entry.savedStateHandle.get<String>("a")?.let { controller.getBackStackEntry(it) } ?: controller.getBackStackEntry("58")
    controller.navigate("x") { popUpTo(controller.getBackStackEntry("59").destination.id) }
    navOptions { controller.getBackStackEntry("60") }
    val x = arrayOf(controller.getBackStackEntry("61"), *arrayOf(controller.getBackStackEntry("62")))
    val y = controller.getBackStackEntry("63") to controller.getBackStackEntry("64")
    for (z in listOf(controller.getBackStackEntry("65"))) { controller.getBackStackEntry("66") }
    while (controller.getBackStackEntry("67").id == "") { break }
    when (val z = controller.getBackStackEntry("68")) { else -> controller.getBackStackEntry("69") }
    if (controller.getBackStackEntry("70").id == "" && controller.getBackStackEntry("71").id == "") return
    snapshotFlow { controller.getBackStackEntry("72") }
    a.invoke()
    { controller.getBackStackEntry("73") }()
    val aa = { x: Int, y: NavBackStackEntry -> controller.getBackStackEntry("74") }
    val bb by remember { lazy { controller.getBackStackEntry("75") } }
    val cc by lazy(controller.getBackStackEntry("76")) { controller.getBackStackEntry("77") }
    controller.createGraph("a") { composable("b") { composable("c") { } } }
    val dd: EntryContent = { composable("d") { } }
    listOf<Content>({ controller.getBackStackEntry("78") })
    listOf<@Composable () -> Unit>({ controller.getBackStackEntry("79") })
    mapOf<String, @Composable () -> Unit>("a" to { controller.getBackStackEntry("80") })
    mapOf("a" to @Composable { controller.getBackStackEntry("81"); Unit })
    return@All composable(controller.getBackStackEntry("82").id) { }
}

abstract class Base(val e: NavBackStackEntry)

@Composable
fun Args(controller: NavController) {
    val a = object : Base(controller.getBackStackEntry("1")) {}
    val b = object : CharSequence by controller.getBackStackEntry("2").id {}
    class C : Base(controller.getBackStackEntry("3"))
    class D(val x: NavBackStackEntry = controller.getBackStackEntry("4"))
    class E { init { controller.getBackStackEntry("5") }; val x by lazy { controller.getBackStackEntry("6") } }
    fun f(x: NavBackStackEntry = controller.getBackStackEntry("7")) = controller.getBackStackEntry("8")
    @Composable fun g(x: NavBackStackEntry = controller.getBackStackEntry("9")) { controller.getBackStackEntry("10") }
    @Composable fun h(x: @Composable () -> Unit = { controller.getBackStackEntry("11") }) { }
}

private fun lazy(e: NavBackStackEntry, f: () -> NavBackStackEntry) = kotlin.lazy(f)

@Composable
fun Remembers(controller: NavController, entry: NavBackStackEntry) {
    remember { Holder { controller.getBackStackEntry("1") } }
    remember { button { controller.getBackStackEntry("2") } }
    remember { listOf(1).map { controller.getBackStackEntry("3") } }
    remember(entry) { listOf(1).map { controller.getBackStackEntry("4") } }
    remember { Base2 { controller.getBackStackEntry("5") } }
    remember { val x = controller.getBackStackEntry("6") ?: null; x }
    remember { listOf(1).forEach { x -> val y = controller.getBackStackEntry("7") ?: null } }
    remember { val y: () -> Unit = { controller.getBackStackEntry("8") }; y }
    remember { val (a, b) = controller.getBackStackEntry("9") to 1; a }
    remember { { val q = remember2 { controller.getBackStackEntry("10") } } }
    remember { val z by lazy { controller.getBackStackEntry("11") }; z }
    remember { object : Base(controller.getBackStackEntry("12")) { init { controller.getBackStackEntry("13") } } }
    remember { object { val x get() = controller.getBackStackEntry("14") } }
    remember { class L { val x = controller.getBackStackEntry("15") }; L() }
    val m = remember { movableContentOf { controller.getBackStackEntry("16") } }
    remember(calculation = @Composable { controller.getBackStackEntry("17") })
    remember(calculation = object : () -> NavBackStackEntry { override fun invoke() = controller.getBackStackEntry("18") })
    remember(calculation = if (entry.id == "") { { controller.getBackStackEntry("19") } } else { { controller.getBackStackEntry("20") } })
    remember(key1 = { controller.getBackStackEntry("21") }, calculation = { controller.getBackStackEntry("22") })
    remember(controller, { controller.getBackStackEntry("23") }) { controller.getBackStackEntry("24") }
    remember { try { controller.getBackStackEntry("25") } catch (e: Exception) { controller.getBackStackEntry("26") } finally { controller.getBackStackEntry("27") } }
    remember { fun(): NavBackStackEntry = controller.getBackStackEntry("28") }
    remember { controller.run { getBackStackEntry("29") } }
    remember(entry) { controller.run { getBackStackEntry("30") } }
    remember { if (true) controller.getBackStackEntry("31") else controller.getBackStackEntry("32") }
}
fun remember2(f: () -> Unit) = f()
class Base2(f: () -> Unit)

val top by lazy { nav().getBackStackEntry("1") }
fun nav(): NavController = TODO()
val topGetter: NavBackStackEntry get() = nav().getBackStackEntry("2")
val topComposable: NavBackStackEntry @Composable get() = nav().getBackStackEntry("3")
val topComposable2: NavBackStackEntry
    @Composable get() { return remember { nav().getBackStackEntry("4") } }
@get:Composable
val topComposable3: NavBackStackEntry get() = nav().getBackStackEntry("5")
val topContent: Content = { nav().getBackStackEntry("6") }
val topContent2 = @Composable { nav().getBackStackEntry("7"); Unit }
val topContent3: @Composable NavBackStackEntry.() -> Unit = { nav().getBackStackEntry("8") }
var topContent4: (@Composable (NavBackStackEntry) -> Unit)? = { nav().getBackStackEntry("9") }
fun defaults(x: @Composable () -> Unit = { nav().getBackStackEntry("10") }, y: Content = { nav().getBackStackEntry("11") }, z: () -> Unit = { nav().getBackStackEntry("12") }) {}
class CtorDefaults(val x: @Composable () -> Unit = { nav().getBackStackEntry("13") }, y: Content = { nav().getBackStackEntry("14") }, z: () -> Unit = { nav().getBackStackEntry("15") })
class Props {
    val x: @Composable () -> Unit = { nav().getBackStackEntry("16") }
    val y: Content = { nav().getBackStackEntry("17") }
    lateinit var z: @Composable () -> Unit
    var w: Content = {}
        set(value) { nav().getBackStackEntry("18") }
    init { z = { nav().getBackStackEntry("19") } }
    companion object { val x: @Composable () -> Unit = { nav().getBackStackEntry("20") } }
}
enum class Tab(val content: @Composable () -> Unit) {
    A({ nav().getBackStackEntry("21") }),
    B(content = { nav().getBackStackEntry("22") }),
    C(@Composable { nav().getBackStackEntry("23") }),
}
object Super : Sup({ nav().getBackStackEntry("24") })
open class Sup(val content: @Composable () -> Unit) { constructor(x: Int) : this({ nav().getBackStackEntry("25") }) }
fun ret(): @Composable () -> Unit = { nav().getBackStackEntry("26") }
fun ret2(): @Composable () -> Unit { return { nav().getBackStackEntry("27") } }
fun NavGraphBuilder.graph(content: @Composable () -> Unit) {
    composable("a") { content(); navigation("a", "b") { composable("c") { } } }
    dialog("b") { composable("d") { } }
    apply { composable("a") { nav().getBackStackEntry("28") } }
    composable("e", content = { e -> remember(e) { nav().getBackStackEntry("29") } })
    composable("e", content = @Composable { e -> nav().getBackStackEntry("30") })
}
