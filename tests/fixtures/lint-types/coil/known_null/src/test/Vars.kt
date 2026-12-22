package test.vars
import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
fun Any?.load(a: Any?, b: () -> Unit) {}
fun String.load(a: Any?, b: () -> Unit) {}
class Holder(val v: Any, var w: Any, @JvmField val x: View) { open val o: Any = ""; val g: Any get() = ""; val d: Any by lazy { "" }; lateinit var l: Any }
class A(image: String, c: Context) {
    val image: ImageView = ImageView(c)
    init { image.load(1) { error("init: the parameter") }; this.image.load(1) { error("init: the property") } }
    val z = run { image.load(1) { error("initializer: the parameter") } }
    val l by lazy { image.load(1) { error("delegate: the parameter") } }
    val o = object : Runnable { override fun run() { image.load(1) { error("object in an initializer: the parameter") } } }
    fun f() { image.load(1) { error("the property") } }
    val y get() = image.load(1) { error("getter: the property") }
}
class C1(b: ImageRequest.Builder) { val b: String = ""; val x = b.apply { error("the parameter b") }; fun f() = b.apply { error("the String b") } }
fun vars(c: Context, h: Holder, k: Boolean) {
    var v: Any = ImageView(c)
    v.load(1) { error("assigned a view") }
    v = ""
    v.load(1) { error("assigned a string") }
    v = ImageView(c)
    v.load(1) { error("assigned a view again") }
    while (k) { v.load(1) { error("loop, reassigned later") }; v = "" }
    v.load(1) { error("after the loop") }
    v = ImageView(c)
    if (k) v = ""
    v.load(1) { error("maybe reassigned") }
    v = ImageView(c)
    try { v = ""; println() } catch (e: Exception) { v.load(1) { error("in catch") } }
    v.load(1) { error("after try") }
    v = ImageView(c)
    val r = { v = "" }
    v.load(1) { error("captured in a lambda that writes") }
    r()
    v.load(1) { error("after r()") }
    var n: View? = null
    n = ImageView(c)
    n.load(1) { error("nullable assigned") }
    n = View(c)
    n.load(1) { error("assigned a View") }
    if (h.v is ImageView) h.v.load(1) { error("stable member") }
    if (h.w is ImageView) h.w.load(1) { error("var member") }
    if (h.o is ImageView) h.o.load(1) { error("open member (final class)") }
    if (h.g is ImageView) h.g.load(1) { error("getter") }
    if (h.d is ImageView) h.d.load(1) { error("delegated") }
    if (h.l is ImageView) h.l.load(1) { error("lateinit") }
    if (h.x is ImageView) h.x.load(1) { error("x") }
    if (h.x !is ImageView) return
    h.x.load(1) { error("x after return") }
    var s: Any = "" 
    s.load(1) { error("string by smart cast") }
    run { s = ImageView(c) }
    s.load(1) { error("written in run") }
    var q: Any = ImageView(c)
    listOf(1).forEach { q.load(1) { error("read in a lambda, q written later") }; q = "" }
    q.load(1) { error("after forEach") }
    val t: Any = ImageView(c)
    t.load(1) { error("val Any initialized with a view") }
    val isV = h.v is ImageView
    if (isV) h.v.load(1) { error("variable condition") }
    val u = h.v as? ImageView
    if (u != null) h.v.load(1) { error("as? not null") }
    u.load(1) { error("nullable view") }
    when (val m = h.v) { is ImageView -> m.load(1) { error("when is") }; is String -> m.load(1) { error("when String") }; else -> m.load(1) { error("when else") } }
    when (h.v) { is ImageView, is String -> h.v.load(1) { error("either") }; !is View -> h.v.load(1) { error("no View") }; else -> h.v.load(1) { error("a View") } }
    if (h.v is ImageView && k || h.v is String) h.v.load(1) { error("or") }
    if (!(h.v !is ImageView)) h.v.load(1) { error("double negation") }
    if (h.v is ImageView == true) h.v.load(1) { error("== true") }
    val e = h.v
    e as ImageView
    e.load(1) { error("as") }
    h.v.load(1) { error("alias of e") }
    var j: Any = h.v
    if (j is ImageView) { j = ""; j.load(1) { error("reassigned after is") } }
    do { j = ImageView(c) } while (k)
    j.load(1) { error("after do while") }
    for (i in 0..1) { j = "" }
    j.load(1) { error("after for") }
}
