package test.pkg.guard

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.composable
import androidx.navigation.compose.navigation

typealias E = NavBackStackEntry
interface Own { fun composable(route: String, c: () -> Unit) {}; fun getBackStackEntry(r: String): Int = 1; fun <T> remember(k: Any?, c: () -> T): T = c() }
interface HasOwner { val owner: E }
interface HasOwnerFn { fun owner(): E }
class Screen { val owner: Any = 1 }
open class Base { open val owner: Any? = null; open fun own(): Any? = null }
class Derived(override val owner: E) : Base() { override fun own(): E = owner }
class Lazyy { lateinit var o: Any; val p: Any? = null }
fun checkOwn(o: Any?): Boolean = o is Own
inline fun <reified T> Any?.isA(): Boolean = this is T
@OptIn(kotlin.contracts.ExperimentalContracts::class)
fun assertE(o: Any?) { kotlin.contracts.contract { returns() implies (o is E) }; if (o !is E) error("") }
@OptIn(kotlin.contracts.ExperimentalContracts::class)
fun NavGraphBuilder.assertOwn() { kotlin.contracts.contract { returns() implies (this@assertOwn is Own) }; if (this !is Own) error("") }
@OptIn(kotlin.contracts.ExperimentalContracts::class)
fun isOwn(o: Any?): Boolean { kotlin.contracts.contract { returns(true) implies (o is Own) }; return o is Own }
@OptIn(kotlin.contracts.ExperimentalContracts::class)
fun Any?.isEntry(): Boolean { kotlin.contracts.contract { returns(true) implies (this@isEntry is E) }; return this is E }

@Composable fun C1(n: NavController, o: Any) { assertE(o); remember(o) { n.getBackStackEntry("1") } }
@Composable fun C2(n: NavController, o: Any) { if (o.isEntry()) remember(o) { n.getBackStackEntry("2") } }
@Composable fun C3(n: NavController, s: Lazyy) { if (s.p.isEntry()) remember(s.p) { n.getBackStackEntry("3") } }
@Composable fun C4(n: NavController, s: Lazyy) { assertE(s.p); remember(s.p) { n.getBackStackEntry("4") } }
@Composable fun NavGraphBuilder.C5() { assertOwn(); composable("5") { } }
@Composable fun C6(g: NavGraphBuilder) { if (isOwn(g)) g.composable("6") { } }
@Composable fun NavGraphBuilder.C7() { if (isOwn(this)) composable("7") { } }
@Composable fun C8(n: NavController) { if (isOwn(n)) { n.getBackStackEntry("8") } }
@Composable fun NavController.C9() { if (isOwn(this)) { getBackStackEntry("9"); this.getBackStackEntry("9b") } }
@Composable fun C10(n: NavController, b: Base) { if (b is Derived) { remember(b.owner) { n.getBackStackEntry("10") }; remember(b.own()) { n.getBackStackEntry("10b") } } }
@Composable fun Base.C11(n: NavController) { if (this is Derived) { remember(owner) { n.getBackStackEntry("11") }; remember(own()) { n.getBackStackEntry("11b") }; remember(this.owner) { n.getBackStackEntry("11c") } } }
@Composable fun C12(n: NavController, b: Base) { with(b) { if (this is Derived) remember(owner) { n.getBackStackEntry("12") } } }
@Composable fun C13(n: NavController, b: Base) { with(b as Derived) { remember(owner) { n.getBackStackEntry("13") } } }
@Composable fun C14(n: NavController, b: Base) { b as Derived; with(b) { remember(owner) { n.getBackStackEntry("14") } }; b.run { remember(owner) { n.getBackStackEntry("14b") } }; b.apply { remember(own()) { n.getBackStackEntry("14c") } } }
@Composable fun C15(n: NavController, b: Base) { b.let { if (it is Derived) remember(it.owner) { n.getBackStackEntry("15") } } }
@Composable fun C16(n: NavController, bs: List<Base>) { for (b in bs) if (b is Derived) remember(b.owner) { n.getBackStackEntry("16") }; bs.forEach { it as Derived; remember(it.owner) { n.getBackStackEntry("16b") } } }
@Composable fun C17(n: NavController, l: Lazyy) { if (l.o is E) remember(l.o) { n.getBackStackEntry("17") }; if (l.p is E) remember(l.p) { n.getBackStackEntry("17b") }; if (l.p is E) remember(l.p.id) { n.getBackStackEntry("17c") } }
@Composable fun C18(n: NavController, a: Any, b: Any) { if (a is E && a == b) remember(b) { n.getBackStackEntry("18") } }
@Composable fun C19(n: NavController, a: E, b: Any) { if (a === b) remember(b) { n.getBackStackEntry("19") } }
@Composable fun C20(n: NavController, b: Any) { val c = b; if (c is E) remember(b) { n.getBackStackEntry("20") }; val d = c as? E ?: return; remember(b, c) { n.getBackStackEntry("20b") } }
@Composable fun C21(n: NavController, b: Any) { val isE = b is E; if (isE) remember(b) { n.getBackStackEntry("21") }; if (!isE) return; remember(b) { n.getBackStackEntry("21b") } }
@Composable fun C22(n: NavController, b: Any) { while (b !is E) { }; remember(b) { n.getBackStackEntry("22") } }
@Composable fun C23(n: NavController, b: Any) { do { val z = 1 } while (b !is E); remember(b) { n.getBackStackEntry("23") } }
@Composable fun C24(n: NavController, b: Any) { try { b as E } finally { }; remember(b) { n.getBackStackEntry("24") } }
@Composable fun C25(n: NavController, b: Any) { when { b !is E -> return }; remember(b) { n.getBackStackEntry("25") } }
@Composable fun C26(n: NavController, b: Any?) { require(b is E?); remember(b) { n.getBackStackEntry("26") }; check(b != null); remember(b) { n.getBackStackEntry("26b") } }
@Composable fun C27(n: NavController, b: Any) { val f: () -> Unit = { b as E }; f(); remember(b) { n.getBackStackEntry("27") } }
@Composable fun C28(n: NavController, b: Any) { run { b as E }; remember(b) { n.getBackStackEntry("28") } }
@Composable fun C29(n: NavController, b: Any) { if (b is E || b is String) remember(b) { n.getBackStackEntry("29") }; if (b is E || b as E == b) remember(b) { n.getBackStackEntry("29b") } }
@Composable fun C30(n: NavController, b: Any) { if (b.isA<E>()) remember(b) { n.getBackStackEntry("30") } }
@Composable fun C31(n: NavController, vararg b: Any) { if (b[0] is E) remember(b[0]) { n.getBackStackEntry("31") } }
@Composable fun C32(n: NavController, b: Any = n as Own) { n.getBackStackEntry("32") }
@Composable fun C33(n: NavController, g: NavGraphBuilder) { g as Own; g.composable("33") { }; g.navigation("a", "33b") { }; with(g) { composable("33c") { }; navigation("a", "33d") { } } }
@Composable fun C34(n: NavController) { n as Own; with(n) { getBackStackEntry("34") }; n.let { it.getBackStackEntry("34b") }; n.also { x -> x.getBackStackEntry("34c") }; n?.getBackStackEntry("34d"); (n).getBackStackEntry("34e"); n!!.getBackStackEntry("34f") }
@Composable fun C35(n: NavController, x: Own?) { if (x === n) n.getBackStackEntry("35"); if (n == x) n.getBackStackEntry("35b"); if (x != n) return; n.getBackStackEntry("35c") }
@Composable fun C36(o: Own, n: NavController) { with(o) { remember(1) { n.getBackStackEntry("36") }; n.getBackStackEntry("36b"); getBackStackEntry("36c") } }
@Composable fun Any.C37(n: NavController) { if (this is Own) remember(1) { n.getBackStackEntry("37") } }
@Composable fun Any.C38(n: NavController, e: E) { if (this is Own) remember(e) { n.getBackStackEntry("38") }; this as Own; remember(e) { n.getBackStackEntry("38b") } }
@Composable fun Any.C39(n: NavController, e: E) { assertOwnAny(); remember(e) { n.getBackStackEntry("39") } }
@OptIn(kotlin.contracts.ExperimentalContracts::class)
fun Any.assertOwnAny() { kotlin.contracts.contract { returns() implies (this@assertOwnAny is Own) }; if (this !is Own) error("") }
@Composable fun C40(s: Screen, n: NavController) { if (s is HasOwner) remember(s.owner) { n.getBackStackEntry("40") } }
@Composable fun C41(s: Any, n: NavController) { if (s is HasOwner) remember(s.owner) { n.getBackStackEntry("41") }; if (s is HasOwnerFn) remember(s.owner()) { n.getBackStackEntry("41b") }; remember(s) { n.getBackStackEntry("41c") } }
@Composable fun C42(n: NavController, l: List<Any>) { l as List<E>; remember(l.first()) { n.getBackStackEntry("42") }; remember(l[0]) { n.getBackStackEntry("42b") }; for (x in l) remember(x) { n.getBackStackEntry("42c") } }
@Composable fun C43(n: NavController, l: Any) { if (l is List<*>) remember(l.first()) { n.getBackStackEntry("43") }; l as Pair<E, E>; remember(l.first) { n.getBackStackEntry("43b") }; val (a, b) = l; remember(a) { n.getBackStackEntry("43c") } }
@Composable fun C44(n: NavController, f: Any) { f as () -> E; remember(f()) { n.getBackStackEntry("44") }; remember(f.invoke()) { n.getBackStackEntry("44b") } }
@Composable fun C45(n: NavController, l: List<Any>) { val k = l as List<E>; remember(l.first()) { n.getBackStackEntry("45") }; remember(k.first()) { n.getBackStackEntry("45b") } }
