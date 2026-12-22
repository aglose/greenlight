package test.loops
import android.widget.ImageView
import coil3.load
fun String.load(a: Any?, b: () -> Unit) = true
fun ok(a: Any?) = true
class A(val v: ImageView, val s: String) {
    fun f() {
        do { val v = ""; println(v) } while (ok(v.load(1) { error("do-while condition: the body's v") }))
        do { val s = this.v; println(s) } while (ok(s.load(1) { error("do-while condition: the body's s") }))
        for (v in listOf("")) { v.load(1) { error("for") } }
        for (v in listOf(v.also { it.load(1) { error("range") } })) { v.load(1) { error("for view") } }
        while (ok(v.load(1) { error("while") })) { val v = ""; v.load(1) { error("in while") } }
        try { val v = "" } catch (v: Exception) { } finally { v.load(1) { error("finally") } }
        when (val v = s) { "" -> v.load(1) { error("subject") }; else -> v.load(2) { error("subject") } }
        if (s.isEmpty()) { val v = "" } else v.load(1) { error("else") }
        val v = v.also { it.load(1) { error("own initializer it") }; v.load(1) { error("own initializer v") } }
        fun v() = ""
        v.load(1) { error("local after") }
        v().load(1) { error("local fun v()") }
        run { val v = v.toString(); v.load(1) { error("shadow in lambda") } }
        val (a, s) = Pair(v, v)
        a.load(1) { error("a") }; s.load(1) { error("s") }
        listOf(1 to v).forEach { (i, v) -> v.load(1) { error("destructured lambda") } }
        listOf("" to 1).forEach { (v, i) -> v.load(1) { error("destructured string") } }
        listOf("").forEach(fun(v) { v.load(1) { error("anonymous function's") } })
    }
    val g: String get() { val field = v; field.load(1) { error("local field") }; return "" }
    var w: ImageView = v
        get() { field.load(1) { error("field") }; return field }
        set(v) { v.load(1) { error("setter") }; field.load(1) { error("field") } }
}
