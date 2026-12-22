package test.pkg.smart

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.lifecycle.LifecycleOwner
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavController
import kotlin.contracts.contract
import kotlin.contracts.InvocationKind

typealias E = NavBackStackEntry
class H(val o: Any?, val h: H?, var v: Any?) { val self get() = this; val own: Any? get() = o; fun m() = o; internal val i: Any? = o; private val p: Any? = o
    @Composable fun Inside(n: NavController) {
        if (o is E) { remember(o) { n.getBackStackEntry("1") }; remember(this.o) { n.getBackStackEntry("2") }; remember(this@H.o) { n.getBackStackEntry("3") } }
        if (this.o is E) { remember(o) { n.getBackStackEntry("4") } }
        if (this@H.o is E) { remember(o) { n.getBackStackEntry("5") }; run { remember(o) { n.getBackStackEntry("6") } } }
        if (h?.o is E) { remember(h.o) { n.getBackStackEntry("7") }; remember(h?.o) { n.getBackStackEntry("8") }; with(h) { remember(o) { n.getBackStackEntry("9") } } }
        if (h?.o is E) h.run { remember(o) { n.getBackStackEntry("10") } }
        if (h?.o is E) h.apply { remember(this.o) { n.getBackStackEntry("11") } }
        if (h?.o is E) h.let { remember(it.o) { n.getBackStackEntry("12") } }
        if (h?.o is E) h.also { x -> remember(x.o) { n.getBackStackEntry("13") } }
        h?.run { if (o is E) remember(h) { n.getBackStackEntry("14") } }
        h?.apply { if (o is E) remember(this@H.h.o) { n.getBackStackEntry("15") } }
        h?.apply { if (this@H.h.o is E) remember(o) { n.getBackStackEntry("16") } }
        h?.let { if (it.o is E) remember(h.o) { n.getBackStackEntry("17") } }
        if (v is E) remember(v) { n.getBackStackEntry("18") }
        if (own is E) remember(own) { n.getBackStackEntry("19") }
        if (m() is E) remember(m()) { n.getBackStackEntry("20") }
        if (i is E) remember(i) { n.getBackStackEntry("21") }
        if (p is E) remember(p) { n.getBackStackEntry("22") }
        val (a, b) = o to 1
        if (o is E) remember(a) { n.getBackStackEntry("23") }
        val c = o
        if (c is E) remember(o) { n.getBackStackEntry("24") }
        val d = this
        if (d.o is E) remember(o) { n.getBackStackEntry("25") }
        if (o is E) remember(d.o) { n.getBackStackEntry("26") }
    }
}

@Composable
fun Chains(n: NavController, x: H, y: H?, z: Any?, l: List<Any?>, arr: Array<Any?>) {
    if (x.o is E) remember(x.o) { n.getBackStackEntry("1") }
    if (y?.o is E) remember(y.o) { n.getBackStackEntry("2") }
    if (y?.h?.o is E) remember(y.h.o) { n.getBackStackEntry("3") }
    val alias = x
    if (alias.o is E) remember(x.o) { n.getBackStackEntry("4") }
    if (x.o is E) remember(alias.o) { n.getBackStackEntry("5") }
    if (x.self.o is E) remember(x.self.o) { n.getBackStackEntry("6") }
    if ((x).o is E) remember(x.o) { n.getBackStackEntry("7") }
    if (l[0] is E) remember(l[0]) { n.getBackStackEntry("8") }
    if (arr[0] is E) remember(arr[0]) { n.getBackStackEntry("9") }
    if (z is H && z.o is E) remember(z.o) { n.getBackStackEntry("10") }
    if ((z as? H)?.o is E) remember(z.o) { n.getBackStackEntry("11") }
    val o = x.o
    if (o is E) { remember(x.o) { n.getBackStackEntry("12") }; remember(o) { n.getBackStackEntry("13") } }
    if (x.o is E) remember(o) { n.getBackStackEntry("14") }
    with(x) { if (o is E) remember(x.o) { n.getBackStackEntry("15") } }
    with(x) { if (x.o is E) remember(this.o) { n.getBackStackEntry("16") } }
    with(x) { if (this.o is E) remember(this.o) { n.getBackStackEntry("17") } }
    x.run { if (this.o is E) remember(x.o) { n.getBackStackEntry("18") } }
    x.let { if (it.o is E) remember(x.o) { n.getBackStackEntry("19") } }
}

@Composable fun Loop(n: NavController, o: Any?, c: Boolean) { while (true) { if (o is E) break }; remember(o) { n.getBackStackEntry("loop") } }
@Composable fun Loop2(n: NavController, o: Any?, c: Boolean) { while (true) { if (o !is E) return; if (c) break }; remember(o) { n.getBackStackEntry("loop2") } }
@Composable fun Loop3(n: NavController, o: Any?, c: Boolean) { for (i in 0..1) { if (o !is E) return }; remember(o) { n.getBackStackEntry("loop3") } }
@Composable fun Loop4(n: NavController, o: Any?, c: Boolean) { do { if (o !is E) return } while (c); remember(o) { n.getBackStackEntry("loop4") } }
@Composable fun Loop5(n: NavController, o: Any?, c: Boolean) { a@ while (true) { while (true) { if (o is E) break@a } }; remember(o) { n.getBackStackEntry("loop5") } }
@Composable fun Loop6(n: NavController, o: Any?, c: Boolean) { do { (o as E) } while (c); remember(o) { n.getBackStackEntry("loop6") } }
@Composable fun Loop7(n: NavController, o: Any?, c: Boolean) { while ((o as E).id == "") { }; remember(o) { n.getBackStackEntry("loop7") } }
@Composable fun Run1(n: NavController, o: Any?, c: Boolean) { run { if (o !is E) return }; remember(o) { n.getBackStackEntry("run1") } }
@Composable fun Run2(n: NavController, o: Any?, c: Boolean) { with(n) { require(o is E) }; remember(o) { n.getBackStackEntry("run2") } }
@Composable fun Run3(n: NavController, o: Any?, c: Boolean) { val r = run { o as E; 1 }; remember(o) { n.getBackStackEntry("run3") } }
@Composable fun Run4(n: NavController, o: Any?, c: Boolean) { n.let { o as E }.id; remember(o) { n.getBackStackEntry("run4") } }
@Composable fun Run5(n: NavController, o: Any?, c: Boolean) { n.takeIf { o is E } ?: return; remember(o) { n.getBackStackEntry("run5") } }
@Composable fun Arg1(n: NavController, o: Any?, c: Boolean) { println(o as E); remember(o) { n.getBackStackEntry("arg1") } }
@Composable fun Arg2(n: NavController, o: Any?, c: Boolean) { "${o as E}"; remember(o) { n.getBackStackEntry("arg2") } }
@Composable fun Arg3(n: NavController, o: Any?, c: Boolean) { val x = listOf((o as E).id); remember(o) { n.getBackStackEntry("arg3") } }
@Composable fun Arg4(n: NavController, o: Any?, c: Boolean) { val x = c && (o as E).id == ""; remember(o) { n.getBackStackEntry("arg4") } }
@Composable fun Arg5(n: NavController, o: Any?, c: Boolean) { val x = (o as E).id == "" && c; remember(o) { n.getBackStackEntry("arg5") } }
@Composable fun Arg6(n: NavController, o: Any?, c: Boolean) { remember((o as E).id) { 1 }; remember(o) { n.getBackStackEntry("arg6") } }
@Composable fun Arg7(n: NavController, o: Any?, c: Boolean) { remember((o as E).id, o) { n.getBackStackEntry("arg7") } }
@Composable fun Arg8(n: NavController, o: Any?, c: Boolean) { remember(o, (o as E).id) { n.getBackStackEntry("arg8") } }
@Composable fun Arg9(n: NavController, o: Any?, c: Boolean) { remember("a".takeIf { o is E }, o) { n.getBackStackEntry("arg9") } }
@Composable fun Arg10(n: NavController, o: Any?, c: Boolean) { remember(o as E?) { n.getBackStackEntry("arg10") }; remember(o) { n.getBackStackEntry("arg10b") } }
@Composable fun Arg11(n: NavController, o: Any?, c: Boolean) { if (o is E?) remember(o) { n.getBackStackEntry("arg11") } }
@Composable fun Arg12(n: NavController, o: Any?, c: Boolean) { if (o == null || o is E) remember(o) { n.getBackStackEntry("arg12") } }
@Composable fun Arg13(n: NavController, o: Any?, c: Boolean) { val x: E = o as? E ?: return; remember(o) { n.getBackStackEntry("arg13") } }
@Composable fun Arg14(n: NavController, o: Any?, c: Boolean) { val x = (o as? E)?.id ?: return; remember(o) { n.getBackStackEntry("arg14") } }
@Composable fun Arg15(n: NavController, o: Any?, c: Boolean) { val x = (o as? E)?.id; if (x == null) return; remember(o) { n.getBackStackEntry("arg15") } }
@Composable fun Arg16(n: NavController, o: Any?, c: Boolean) { val x = (o as? E)?.id; x ?: return; remember(o) { n.getBackStackEntry("arg16") } }
@Composable fun Arg17(n: NavController, o: Any?, c: Boolean) { (o as? E)?.id!!; remember(o) { n.getBackStackEntry("arg17") } }
@Composable fun Arg18(n: NavController, o: Any?, c: Boolean) { val x = o as? E; x!!; remember(o) { n.getBackStackEntry("arg18") } }
@Composable fun Arg19(n: NavController, o: Any?, c: Boolean) { val x = o as? E; if (x?.id == "a") remember(o) { n.getBackStackEntry("arg19") } }
@Composable fun Arg20(n: NavController, o: Any?, c: Boolean) { val x = o as? E; x?.let { remember(o) { n.getBackStackEntry("arg20") } } }
@Composable fun Arg21(n: NavController, o: Any?, c: Boolean) { val x = o as? E; if (x == null) error("a"); remember(o) { n.getBackStackEntry("arg21") } }
@Composable fun Arg22(n: NavController, o: Any?, c: Boolean) { val x = o as? E; require(x != null); remember(o) { n.getBackStackEntry("arg22") } }
@Composable fun Arg23(n: NavController, o: Any?, c: Boolean) { val x = o as? E; requireNotNull(x); remember(o) { n.getBackStackEntry("arg23") } }
@Composable fun Arg24(n: NavController, o: Any?, c: Boolean) { val x = o as? E; if (!x.isNull()) remember(o) { n.getBackStackEntry("arg24") } }
@Composable fun Arg25(n: NavController, o: String?, p: Any?) { if ((p as? E) != null && !o.isNullOrEmpty()) remember(p) { n.getBackStackEntry("arg25") } }
fun Any?.isNull(): Boolean { contract { returns(false) implies (this@isNull != null) }; return this == null }
inline fun once(b: () -> Unit) { contract { callsInPlace(b, InvocationKind.EXACTLY_ONCE) }; b() }
inline fun maybe(b: () -> Unit) { b() }
@Composable fun Con1(n: NavController, o: Any?) { once { o as E }; remember(o) { n.getBackStackEntry("con1") } }
@Composable fun Con2(n: NavController, o: Any?) { maybe { o as E }; remember(o) { n.getBackStackEntry("con2") } }
@Composable fun Con3(n: NavController, o: Any?) { val x: Any; once { x = o as E }; remember(x) { n.getBackStackEntry("con3") } }
@Composable fun Con4(n: NavController, o: Any?) { if (o is E) once { remember(o) { n.getBackStackEntry("con4") } } }
@Composable fun Con5(n: NavController, o: Any?) { if (o is E) { val f: @Composable () -> Unit = { remember(o) { n.getBackStackEntry("con5") } } } }
@Composable fun Con6(n: NavController, o: Any?) { var x = o; if (x is E) { val f: @Composable () -> Unit = { remember(x) { n.getBackStackEntry("con6") } } } }
@Composable fun Con7(n: NavController, o: Any?) { var x = o; if (x is E) { val f: @Composable () -> Unit = { remember(x) { n.getBackStackEntry("con7") } }; x = 1 } }
@Composable fun Con8(n: NavController, o: Any?) { var x: Any? by remember { mutableStateOf(o) }; if (x is E) remember(x) { n.getBackStackEntry("con8") }; x = n.getBackStackEntry("con8b"); remember(x) { n.getBackStackEntry("con8c") } }
@Composable fun Eq1(n: NavController, o: Any?, e: E) { when { o == e -> remember(o) { n.getBackStackEntry("eq1") }; o === e -> remember(o) { n.getBackStackEntry("eq2") } } }
@Composable fun Eq2(n: NavController, o: LifecycleOwner, e: E?) { if (o === e) remember(o) { n.getBackStackEntry("eq3") }; if (e === o) remember(e) { n.getBackStackEntry("eq4") }; if (o == e) remember(o) { n.getBackStackEntry("eq5") } }
@Composable fun Eq3(n: NavController, o: Any?, e: E) { when (o) { e -> remember(o) { n.getBackStackEntry("eq6") }; e, 1 -> remember(o) { n.getBackStackEntry("eq7") } } }
@Composable fun Nots(n: NavController, o: Any?) { if (o !is String && o !is E) return; remember(o) { n.getBackStackEntry("not1") } }
@Composable fun Nots2(n: NavController, o: Any?) { if (!(o !is E)) remember(o) { n.getBackStackEntry("not2") }; if (!(!(o is E))) remember(o) { n.getBackStackEntry("not3") } }
@Composable fun Nots3(n: NavController, o: Any?) { if ((o is E).not()) return; remember(o) { n.getBackStackEntry("not4") } }
@Composable fun Nots4(n: NavController, o: Any?) { if (o is E != true) return; remember(o) { n.getBackStackEntry("not5") } }
@Composable fun Nots5(n: NavController, o: Any?) { if ((o is E) and (o != null)) remember(o) { n.getBackStackEntry("not6") } }
@Composable fun Nots6(n: NavController, o: Any?) { val x = !(o is E); if (x) return; remember(o) { n.getBackStackEntry("not7") } }
@Composable fun Nots7(n: NavController, o: Any?) { when (o is E) { true -> remember(o) { n.getBackStackEntry("not8") }; false -> remember(o) { n.getBackStackEntry("not9") } } }
@Composable fun Nots8(n: NavController, o: Any?) { when (o) { !is E, null -> return }; remember(o) { n.getBackStackEntry("not10") } }
@Composable fun Nots9(n: NavController, o: Any?) { when (o) { is String, is Int -> return; is E -> {}; else -> return }; remember(o) { n.getBackStackEntry("not11") } }
@Composable fun Nots10(n: NavController, o: Any?, c: Boolean) { when { o !is E -> return; c -> return }; remember(o) { n.getBackStackEntry("not12") } }
@Composable fun Guard(n: NavController, o: Any?, c: Boolean) { when (o) { is LifecycleOwner if o is E -> remember(o) { n.getBackStackEntry("guard1") }; is String if c -> remember(o) { n.getBackStackEntry("guard2") } } }
@Composable fun Early(n: NavController, o: Any?, c: Boolean): Any? { return if (o !is E) null else remember(o) { n.getBackStackEntry("early1") } }
@Composable fun Early2(n: NavController, o: Any?, c: Boolean): Any? = (o as? E)?.let { remember(o) { n.getBackStackEntry("early2") } } ?: remember(o) { n.getBackStackEntry("early3") }
@Composable fun Early3(n: NavController, o: Any?, c: Boolean): Any? = o.takeIf { it is E }?.let { remember(it) { n.getBackStackEntry("early4") } }
@Composable fun Early4(n: NavController, o: Any?, c: Boolean) { val x = o; val y = x; if (y is E) { remember(o) { n.getBackStackEntry("early5") }; remember(x) { n.getBackStackEntry("early6") } } }
@Composable fun Early5(n: NavController, o: Any?, c: Boolean) { val x = o ?: return; x as E; remember(o) { n.getBackStackEntry("early7") } }
@Composable fun Early6(n: NavController, o: Any?, c: Boolean) { val x = o!!; x as E; remember(o) { n.getBackStackEntry("early8") } }
@Composable fun Early7(n: NavController, o: Any?, c: Boolean) { val x = (o); if (x is E) remember(o) { n.getBackStackEntry("early9") } }
@Composable fun Early8(n: NavController, o: Any?, c: Boolean) { val x = if (c) o else return; if (x is E) remember(o) { n.getBackStackEntry("early10") } }
@Composable fun Early9(n: NavController, o: Any?, c: Boolean) { val x = o as LifecycleOwner; if (x is E) remember(o) { n.getBackStackEntry("early11") } }
@Composable fun Early10(n: NavController, o: Any?, c: Boolean) { val x = o as? LifecycleOwner; if (x is E) remember(o) { n.getBackStackEntry("early12") } }
@Composable fun <T> Gen1(n: NavController, o: T) { if (o is E) remember(o) { n.getBackStackEntry("gen1") } }
@Composable fun <T : Any> Gen2(n: NavController, o: T?) { remember(o as T) { n.getBackStackEntry("gen2") } }
@Composable fun <T : LifecycleOwner> Gen3(n: NavController, o: T) where T : Comparable<T> { remember(o) { n.getBackStackEntry("gen3") } }
@Composable inline fun <reified T> Gen4(n: NavController, o: Any?) { if (o is T) remember(o) { n.getBackStackEntry("gen4") } }
@Composable fun Try1(n: NavController, o: Any?) { try { o as E } catch (e: Exception) { }; remember(o) { n.getBackStackEntry("try1") } }
@Composable fun Try2(n: NavController, o: Any?) { val x = try { o as E } catch (e: Exception) { return }; remember(o) { n.getBackStackEntry("try2") }; remember(x) { n.getBackStackEntry("try3") } }
@Composable fun Try3(n: NavController, o: Any?) { try { } finally { o as E }; remember(o) { n.getBackStackEntry("try4") } }
@Composable fun Var1(n: NavController, o: Any?, e: E) { var x: Any? = o; x = e; remember(x) { n.getBackStackEntry("var1") }; run { x = 1 }; remember(x) { n.getBackStackEntry("var2") } }
@Composable fun Var2(n: NavController, o: Any?, e: E, c: Boolean) { var x: Any? = o; if (c) x = e else x = n.getBackStackEntry("v"); remember(x) { n.getBackStackEntry("var3") } }
@Composable fun Var3(n: NavController, o: Any?, e: E, c: Boolean) { val x: Any?; if (c) x = e else x = n.getBackStackEntry("v"); remember(x) { n.getBackStackEntry("var4") } }
@Composable fun Var4(n: NavController, o: Any?, e: E, c: Boolean) { val x: Any?; x = if (c) e else e; remember(x) { n.getBackStackEntry("var5") } }
@Composable fun Var5(n: NavController, o: Any?, e: E, c: Boolean) { val x: Any? = if (c) e else null; remember(x) { n.getBackStackEntry("var6") } }
@Composable fun Var6(n: NavController, o: Any?, e: E, c: Boolean) { val x: Any? = e; val y = x; remember(y) { n.getBackStackEntry("var7") } }
@Composable fun Var7(n: NavController, o: Any?, e: E?, c: Boolean) { val x: Any? = e; remember(x) { n.getBackStackEntry("var8") }; if (x != null) remember(x) { n.getBackStackEntry("var9") } }
@Composable fun Var8(n: NavController, o: Any?, e: E?, c: Boolean) { var x: Any? = e; while (c) { remember(x) { n.getBackStackEntry("var10") }; x = o } }
@Composable fun Var9(n: NavController, o: Any?, e: E, c: Boolean) { var x: Any? = e; try { x = o } catch (e: Exception) { }; remember(x) { n.getBackStackEntry("var11") } }
@Composable fun Var10(n: NavController, o: Any?, e: E, c: Boolean) { var x: Any? = o; (x) = e; remember(x) { n.getBackStackEntry("var12") }; val z: LifecycleOwner = e; val w: Any = z; remember(w) { n.getBackStackEntry("var13") } }
@Composable fun Var11(n: NavController, o: Any?, e: E, c: Boolean) { lateinit var x: Any; x = e; remember(x) { n.getBackStackEntry("var14") } }
@Composable fun Var12(n: NavController, o: Any?, e: E, c: Boolean) { val x: Any = remember { e }; remember(x) { n.getBackStackEntry("var15") }; val y: Any = e.apply { }; remember(y) { n.getBackStackEntry("var16") } }
@Composable fun NavBackStackEntry.Ext(n: NavController) { val x: Any = this; remember(x) { n.getBackStackEntry("ext1") }; val y: LifecycleOwner = this@Ext; remember(y) { n.getBackStackEntry("ext2") } }
@Composable fun LifecycleOwner.Ext2(n: NavController) { val x = this; if (x is E) remember(this) { n.getBackStackEntry("ext3") }; if (this is E) remember(x) { n.getBackStackEntry("ext4") } }
@Composable fun LifecycleOwner.Ext3(n: NavController) { this as E; remember(this) { n.getBackStackEntry("ext5") }; with(n) { remember(this@Ext3) { getBackStackEntry("ext6") } } }
@Composable fun LifecycleOwner.Ext4(n: NavController) { apply { if (this is E) { remember(this) { n.getBackStackEntry("ext7") }; remember(this@Ext4) { n.getBackStackEntry("ext8") } } } }
