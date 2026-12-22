package test.ctx

import android.content.Context
import android.util.Log
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest

open class Logger { fun error(message: String) = Unit }
interface HasLogger { fun error(message: CharSequence) }
@DslMarker annotation class Dsl
@Dsl class DslOuter { fun error(m: String) = Unit; fun inner(b: DslInner.() -> Unit) = Unit }
@Dsl class DslInner { fun other() = Unit }

context(l: Logger) fun named(view: ImageView) = view.load(1) { error("context parameter") }
context(_: Logger) fun unnamed(view: ImageView) = view.load(1) { error("unnamed context parameter") }
class Outer(val view: ImageView) {
    fun f(o: DslOuter) {
        with(o) { view.load(1) { error("dsl receiver") } }
        o.apply { inner { view.load(1) { error("dsl outer") } } }
    }
}

class Delegated(l: HasLogger, val view: ImageView) : HasLogger by l {
    fun f() { view.load(1) { error("delegated"); error(StringBuilder()); error(1) } }
}

sealed class S(val view: ImageView) {
    fun error(m: Int) = Unit
    class A(view: ImageView) : S(view) { fun f() = view.load(1) { error("not int"); error(1) } }
    inner class B { fun f() = view.load(1) { error("not int"); error(1) } }
    object C : S(ImageView(null)) { fun f() = view.load(1) { error("not int"); error(1) } }
}
private typealias Err = (String) -> Unit
fun aliasParam(view: ImageView, error: Err) = view.load(1) { error("alias") }
fun aliasNull(view: ImageView, error: Err?) = view.load(1) { error("alias null") }
fun aliasNull2(view: ImageView, error: Err?) { if (error != null) view.load(1) { error("alias null checked") } }
fun <F : (String) -> Unit> boundF(view: ImageView, error: F) = view.load(1) { error("bound fn") }
fun kfun(view: ImageView, error: kotlin.reflect.KFunction1<String, Unit>) = view.load(1) { error("kfunction") }
fun fun1(view: ImageView, error: Function1<String, Unit>) = view.load(1) { error("Function1") }
fun fun1s(view: ImageView, error: Function1<*, Unit>) = view.load(1) { error("Function1 star") }
fun kprop(view: ImageView, error: kotlin.reflect.KProperty1<String, Int>) = view.load(1) { error("kprop") }
fun susp(view: ImageView, error: suspend (String) -> Unit) = view.load(1) { error("suspend fn value") }
fun compFn(view: ImageView, error: String.() -> Unit) = view.load(1) { error("ext fn value") }
fun dyn(view: ImageView, vararg error: String) = view.load(1) { error("vararg name") }
fun loop(view: ImageView, l: List<(String) -> Unit>) { for (error in l) view.load(1) { error("loop") } }
fun destr(view: ImageView, l: Pair<(String) -> Unit, Int>) { val (error, x) = l; view.load(1) { error("destructured") } }
fun destrL(view: ImageView, l: Map<(String) -> Unit, Int>) { l.forEach { (error, x) -> view.load(1) { error("destructured lambda") } } }
fun whenS(view: ImageView, l: (String) -> Unit) { when (val error = l) { else -> view.load(1) { error("when subject") } } }
fun lamP(view: ImageView, l: List<(String) -> Unit>) { l.forEach { error -> view.load(1) { error("lambda param") } } }
fun later(view: ImageView, l: (String) -> Unit) { val error: (String) -> Unit; error = l; view.load(1) { error("assigned later") } }
fun obj(view: ImageView) { val error = object { operator fun invoke(s: String) = Unit }; view.load(1) { error("anonymous object") } }
fun lamv(view: ImageView) { val error = { s: String -> Unit }; view.load(1) { error("lambda var") } }
fun lamr(view: ImageView) { val error = Logger()::error; view.load(1) { error("ref var") } }
fun lamf(view: ImageView) { val error = fun(s: String) = Unit; view.load(1) { error("anon fun var") } }
fun lame(view: ImageView, f: Boolean) { val error = if (f) { { s: String -> Unit } } else { { s: String -> Unit } }; view.load(1) { error("if var") } }
operator fun Throwable.invoke(s: String) = Unit
fun caught(view: ImageView) { try { } catch (error: Exception) { view.load(1) { error("caught with invoke") } } }
fun caught2(view: ImageView) { try { } catch (error: Exception) { view.load(1) { error(1) } } }
fun paramStr(view: ImageView, error: String?) = view.load(1) { error(error ?: "x"); error("String param") }
class PropInvoke(val view: ImageView, val error: Int) { operator fun Int.invoke(s: String) = Unit
  fun f() = view.load(1) { error("member ext invoke") } }
class PropInvoke2(val view: ImageView, val error: Int) { 
  fun f() { operator fun Int.invoke(s: String) = Unit; view.load(1) { error("local ext invoke") } } }
