package test.called

import android.widget.ImageView
import coil3.load

open class Logger { fun error(message: String) = Unit }

fun f(v: ImageView, l: Logger) {
    { v.load(1) { error("called first") } }()
    v.id;
    { v.load(1) { error("called") } }()
    ({ v.load(1) { error("parens") } })()
    { v.load(1) { error("invoke") } }.invoke()
    { v.load(1) { error("statement") } };
    { x: Int -> v.load(1) { error("called with argument") } }(1);
    { v.load(1) { error("run") } }.run { this() }
    val a = { v.load(1) { error("value") } }()
    val b = { v.load(1) { error("value invoke") } }.invoke()
    val c = { x: Logger -> v.load(1) { error("value argument") } }(l);
    fun() { v.load(1) { error("anonymous") } }();
    (fun Logger.() { v.load(1) { error("anonymous with a receiver") } })(l)
    v.load(1, builder = { { error("nested") }() })
    v.load(1) { { error("nested called") }() }
    v.load(1) { { error("nested statement") } }
    v.load(1) { ({ error("nested parens") })() }
    v.load(1) { { error("nested invoke") }.invoke() }
}
