package test.places

import android.widget.ImageView
import coil3.load

interface R { val y: Int }
open class S(val a: Any)
fun interface R2 { fun go(): Any }
fun mk(a: Any): (Any) -> Any = { it }
fun annotation1(a: Any) = a
class Ob { fun fn(a: Any) = a; fun mk(a: Any): (Any) -> Any = { it }; val fnv: (Any) -> Any = { it }; infix fun infx(a: Any) = a; operator fun invoke(a: Any) = a; operator fun get(a: Any) = a; operator fun set(a: Any, b: Any) = Unit; operator fun plusAssign(a: Any) = Unit; var p: Any = 1; val q: Ob? = null }

fun a0(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = when (x) { is String if (error("guard") == 1) -> 1; else -> 2 } } }
fun a1(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = when { x is String && error("and") == 1 -> 1; else -> 2 } } }
fun a2(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = when (error("subject")) { error("cond") -> 1; in 1..error("range") as Int -> 2; !in listOf(error("notin")) -> 3; else -> 4 } } }
fun a3(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = error("ref")::toString } }
fun a4(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = error("cls")::class.java } }
fun a5(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = (error("dref") as String)::length.get() } }
fun a6(v: ImageView, x: Any?, ob: Ob) { v.load(1) { error("postfix")!! } }
fun a7(v: ImageView, x: Any?, ob: Ob) { v.load(1) { var i = error("inc") as Int; i++; i = -(error("neg") as Int); i += error("pluseq") as Int } }
fun a8(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = listOf(*arrayOf(error("spread"))) } }
fun a9(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = arrayOf(1)[error("index") as Int] } }
fun a10(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = (error("arr") as Array<Int>)[0] } }
fun a11(v: ImageView, x: Any?, ob: Ob) { v.load(1) { (error("arrset") as Array<Int>)[error("arrseti") as Int] = error("arrsetv") as Int } }
fun a12(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = (error("callee") as () -> Int)() } }
fun a13(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = (error("calleearg") as (Any) -> Int)(error("calleeargv")) } }
fun a14(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = mk(error("mkarg"))(error("mkarg2")) } }
fun a15(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = mk({ error("mklam") })({ error("mklam2") }) } }
fun a16(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = mk { error("mktrail") } (1) } }
fun a17(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = mk { error("mktrail") }(1) } }
fun a18(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = ob.fn(error("obfn")) } }
fun a19(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = ob.mk(error("obmk"))(error("obmk2")) } }
fun a20(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = ob.fnv(error("fnv")) } }
fun a21(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = ob.fnv.invoke(error("fnvi")) } }
fun a22(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = (ob.fnv)(error("paren")) } }
fun a23(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = (if (x == 1) ob.fnv else ob.fnv)(error("ifcallee")) } }
fun a24(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = (if (error("ifc") == 1) ob.fnv else ob.fnv)(1) } }
fun a25(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = ob.also { error("also") }.fnv(1) } }
fun a26(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = ob.also { error("also2") }.mk(1)(2) } }
fun a27(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = ob?.fnv?.invoke(error("safe")) } }
fun a28(v: ImageView, x: Any?, ob: Ob) { v.load(1) { l1@ for (q in 1..2) { if (error("brk") == 1) break@l1; error("inloop") } } }
fun a29(v: ImageView, x: Any?, ob: Ob) { v.load(1) { do { val z = error("dobody") } while (error("dowhile") == z) } }
fun a30(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val o = object : R by (error("objdeleg") as R) { val a = error("objprop"); override val y: Int get() = error("objget") as Int } } }
fun a31(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val o = object : S(error("objsuper")) { } } }
fun a32(v: ImageView, x: Any?, ob: Ob) { v.load(1) { class L(val a: Any = error("lctor")) : S(error("lsuper")) { init { error("linit") }; val b by lazy { error("llazy") }; constructor(z: Int) : this(error("lthis")) { error("lbody") } } } }
fun a33(v: ImageView, x: Any?, ob: Ob) { v.load(1) { fun lf(a: Any = error("lfdef")): Any = error("lfbody") } }
fun a34(v: ImageView, x: Any?, ob: Ob): Any { val q = v.load(1) { listOf(1).forEach { error("r") } }; fun lf(a: Any = v.load(1) { error("lfdef") }): Any { return v.load(1) { error("lfret") } } }
fun a35(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val f = fun(a: Any): Any = error("anon") } }
fun a36(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val f = { a: Any -> error("lam") } } }
fun a37(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val f: (Any) -> Any = { (a, b) -> error("lamd") }.let { TODO() } } }
fun a38(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val (a, b) = error("destr") as Pair<Any, Any> } }
fun a39(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val a by lazy { error("lazy") } } }
fun a40(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val a by error("delegate") as Lazy<Int> } }
fun a41(v: ImageView, x: Any?, ob: Ob) { v.load(1) { lateinit var a: String; a = error("late") as String } }
fun a42(v: ImageView, x: Any?, ob: Ob) { v.load(1) { "${error("tpl")} ${"nested ${error("tpl2")}"}" } }
fun a43(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val s = """${error("raw")}""" + 'c' + error("concat") } }
fun a44(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val s = "a" + error("c1") + "b" + error("c2") + "c" } }
fun a45(v: ImageView, x: Any?, ob: Ob): Any { val q = v.load(1) { listOf(1).forEach { error("r") } }; return v.load(1) { error("ret") } }
fun a46(v: ImageView, x: Any?, ob: Ob) { v.load(1) { throw error("throw") as Throwable } }
fun a47(v: ImageView, x: Any?, ob: Ob) { v.load(1) { if (error("ifcond") == 1) else error("emptythen") } }
fun a48(v: ImageView, x: Any?, ob: Ob) { v.load(1) { if (x == 1) error("onlythen") } }
fun a49(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = if (x == 1) { error("t1"); error("t2") } else if (x == 2) error("t3") else { error("t4") } } }
fun a50(v: ImageView, x: Any?, ob: Ob) { v.load(1) { try { error("try") } catch (z: Exception) { error("catch") } finally { error("finally") } } }
fun a51(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = x ?: error("elvis") } }
fun a52(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = x ?: error("elvis1") ?: error("elvis2") } }
fun a53(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = (x as? String)?.length ?: error("selvis") } }
fun a54(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = error("cmp") as Int > 1 && error("cmp2") as Int in 1..2 || !(error("cmp3") as Boolean) } }
fun a55(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = x == error("eq") || x === error("ideq") || x != error("neq") } }
fun a56(v: ImageView, x: Any?, ob: Ob) { v.load(1) { @Suppress("x") error("annotated") } }
fun a57(v: ImageView, x: Any?, ob: Ob) { v.load(1) { @Suppress("x") run { error("annotatedrun") } } }
fun a58(v: ImageView, x: Any?, ob: Ob) { v.load(1) { lab@ error("labeled") } }
fun a59(v: ImageView, x: Any?, ob: Ob) { v.load(1) { lab@ { error("labeledlambda") } } }
fun a60(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = lab@ { error("labeledlambdaval") } } }
fun a61(v: ImageView, x: Any?, ob: Ob) { v.load(1) { (error("par")); ((error("parpar"))) } }
fun a62(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = x.let { y -> { error("inner") } } } }
fun a63(v: ImageView, x: Any?, ob: Ob) { v.load(1) { x.apply { ob.apply { error("nested") } } } }
fun a64(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = error("a").let { error("b") }.run { error("c") } } }
fun a65(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = error("a").hashCode().plus(error("b") as Int).let { it + error("c") as Int } } }
fun a66(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = ob infx error("infx") } }
fun a67(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = error("infxl") to error("infxr") } }
fun a68(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = 1 shl error("shl") as Int } }
fun a69(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = error("isx") is String } }
fun a70(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = error("asx") as? String } }
fun a71(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = arrayOf(error("lit")) } }
fun a72(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = object { val a = error("anonobj"); fun q() = error("anonobjf") }.q() } }
fun a73(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = Runnable { error("sam") } } }
fun a74(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = R2 { error("sam2") } } }
fun a75(v: ImageView, x: Any?, ob: Ob) { v.load(1) { ob.fn(a = error("named")) } }
fun a76(v: ImageView, x: Any?, ob: Ob) { v.load(1) { ob { error("invoke") } } }
fun a77(v: ImageView, x: Any?, ob: Ob) { v.load(1) { ob[error("get")] = error("set") } }
fun a78(v: ImageView, x: Any?, ob: Ob) { v.load(1) { ob += error("plusassign") } }
fun a79(v: ImageView, x: Any?, ob: Ob) { v.load(1) { ob.p = error("setter") } }
fun a80(v: ImageView, x: Any?, ob: Ob) { v.load(1) { ob.p += error("setterplus") as Int } }
fun a81(v: ImageView, x: Any?, ob: Ob) { v.load(1) { ob?.p = error("safesetter") } }
fun a82(v: ImageView, x: Any?, ob: Ob) { v.load(1) { ob?.q?.p = error("safesetter2") } }
fun a83(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val e2 = error("x"); val e3 = e2 } }
fun a84(v: ImageView, x: Any?, ob: Ob) { v.load(1) { suspend { error("suspend") } } }
fun a85(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = suspend { error("suspend val") } } }
fun a86(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r: suspend () -> Unit = { error("suspend typed") } } }
fun a87(v: ImageView, x: Any?, ob: Ob) { v.load(1) { val r = annotation1(error("last")) } }
class Cl(val v: ImageView, val d: Any = v.load(1) { error("ctor default") }, e: Any = v.load(1) { error("ctor default 2") }) {
    var g: Any = v.load(1) { error("field") }
        get() { v.load(1) { error("getter") }; return field }
        set(value) { v.load(1) { error("setter") }; field = value }
    var h: Any = v.load(1) { error("private set") }
        private set
    fun def(a: Any = v.load(1) { error("fun default") }) = Unit
    @JvmOverloads fun defo(a: Any = v.load(1) { error("overloads default") }, b: Int = 1) = Unit
    companion object {
        val w = ImageView(null)
        val s = w.load(1) { error("companion") }
        @JvmStatic val s2 = w.load(1) { error("companion static") }
        @JvmField val s3: Any = w.load(1) { error("companion field") }
        @JvmStatic fun st() = w.load(1) { error("static fun") }
        const val C = 1
    }
}
data class Da(val v: ImageView, val d: Any = v.load(1) { error("data default") })
enum class En(val a: Any) { A(ImageView(null).load(1) { error("entry argument") }) { override fun q() = ImageView(null).load(1) { error("entry member") } }; abstract fun q(): Any }
object Oo { val a = ImageView(null).load(1) { error("object field") }; init { ImageView(null).load(1) { error("object init") } } }
inline fun <reified T> inl(v: ImageView) = v.load(1) { error("inline reified") }
@Deprecated("", level = DeprecationLevel.HIDDEN) fun hid(v: ImageView) = v.load(1) { error("hidden") }
@Deprecated("") fun dep(v: ImageView) = v.load(1) { error("deprecated") }
@JvmSynthetic fun syn(v: ImageView) = v.load(1) { error("synthetic") }
private val pv = ImageView(null).load(1) { error("top private") }
val tl by lazy { ImageView(null).load(1) { error("top lazy") } }
@JvmInline value class Va(val v: ImageView) { fun f() = v.load(1) { error("value class") }; val g get() = v.load(1) { error("value class getter") } }
fun Va.ex() = v.load(1) { error("value class extension") }
fun vp(a: Va) = a.v.load(1) { error("value class parameter") }
annotation class An(val x: Int) { companion object { val a = ImageView(null).load(1) { error("annotation companion") } } }
internal class In(v: ImageView) { internal fun f(v: ImageView) = v.load(1) { error("internal") }; internal val p = v.load(1) { error("internal prop") } }
external fun ext(v: Any = ImageView(null).load(1) { error("external default") })
abstract class Ab { abstract fun f(a: Any = ImageView(null).load(1) { error("abstract default") }) }
interface If { fun f(a: Any = ImageView(null).load(1) { error("interface default") }); val g: Any get() = ImageView(null).load(1) { error("interface getter") } }
