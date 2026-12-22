package test.scope

import android.app.Activity
import android.content.Context
import android.view.View
import android.view.LayoutInflater
import android.widget.ImageView
import coil3.load
import coil3.loadAny
import coil3.request.ImageRequest
import coil3.request.ImageRequest.Builder
import coil3.request.crossfade
import coil3.request.placeholder
import coil3.request.target
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*

open class Logger { fun error(message: String) = Unit; var tag = ""; operator fun invoke(b: Logger.() -> Unit) = Unit }
interface LogOwner { val logger: Logger; fun ImageView.error(s: String) = Unit }
interface CoLogger : CoroutineScope { fun error(s: String) }
abstract class Vm { protected open val error: MutableStateFlow<String?> = MutableStateFlow(null); protected fun error(s: Throwable) = Unit }
class VmI : Vm() { fun f(v: ImageView) { v.load(1) { error("flow prop"); error(1); error(Exception()) } } }
class VmJ(override val error: MutableStateFlow<String?>) : Vm() { fun f(v: ImageView) { v.load(1) { error("flow prop") } } }
operator fun <T> StateFlow<T>.invoke(): T = value
class VmK { val error = MutableStateFlow(""); fun f(v: ImageView) { v.load(1) { error("flow with invoke()"); error(error.value) } } }
class StateX { data class Ui(val error: String?, val onError: (String) -> Unit)
  fun f(v: ImageView, s: Ui) { with(s) { v.load(1) { error(error ?: "x"); onError("a") } } ; val (error, onError) = s; v.load(1) { error("destr") } } }
class Act : Activity(), LogOwner { override val logger = Logger()
  fun f(v: ImageView) { v.load(1) { error("log owner") }; v.apply { load(1) { error("log owner ext") } }; logger { v.load(1) { error("logger invoke") } } } }
class Adapter(val ctx: Context, val scope: CoroutineScope) {
  inner class Vh(val iv: ImageView) { fun bind(url: String, l: (String) -> Unit) {
     iv.load(url) { crossfade(true); placeholder(1); error("bind") }
     scope.launch { iv.load(url) { error("launch") } }
     scope.launch(Dispatchers.Main) { withContext(Dispatchers.IO) { iv.load(url) { error("withContext") } } }
     flowOf(1).onEach { iv.load(url) { error("onEach") } }.catch { iv.load(url) { error("catch") } }.launchIn(scope)
     flow { emit(1); iv.load(url) { error("flow") } }
     channelFlow<Int> { iv.load(url) { error("channelFlow") } }
     iv.setOnClickListener { iv.load(url) { error("click") } }
     iv.setOnClickListener { v -> (v as ImageView).load(url) { error("click cast") } }
     iv.setOnClickListener { v -> v as ImageView; v.load(url) { error("click smart") } }
     iv.post { iv.load(url) { error("post") } }
     iv.apply { visibility = View.VISIBLE; load(url) { error("apply load") } }
     iv.run { load(url) { error("run load") } }
     with(iv) { load(url) { error("with load") } }
     iv.also { it.load(url) { error("also load") } }
     iv.let { v -> v.load(url) { error("let load") } }
     ImageRequest.Builder(ctx).data(url).apply { error("builder apply") }.build()
     ImageRequest.Builder(ctx).data(url).target(iv).listener(onError = { _, r -> error("listener") }).build()
     ImageRequest.Builder(ctx).data(url).target(onError = { error("target") }, onStart = { error("target start") }).build()
     ImageRequest.Builder(ctx).data(url).target { error("target success") }.build()
     ImageRequest.Builder(ctx).listener(onStart = {}, onSuccess = { _, _ -> error("success") })
     iv.load(url) { listener(onError = { _, result -> error("listener in load"); error(result.throwable) }) }
     iv.load(url) { target(onError = { error("target in load") }) }
     iv.load(url) { listener { _, _ -> error("one lambda") } }
     iv.load(url) { if (url.isEmpty()) error("empty url") else data(url) }
     iv.load(url) { data(url.ifEmpty { error("ifEmpty") }) }
     iv.load(url.ifEmpty { error("argument, not in the lambda") }) { crossfade(true) }
     iv.load(url).also { error("disposable") }
     l.let { error -> iv.load(url) { error("lambda param") } }
     iv.loadAny(url) { error("loadAny") }
  } }
}
fun CoLogger.colog(iv: ImageView) = launch { iv.load(1) { error("colog launch") } }
fun CoroutineScope.sc(iv: ImageView) = launch { iv.load(1) { error("scope launch") } }
suspend fun ss(iv: ImageView, l: CoLogger) = coroutineScope { iv.load(1) { error("coroutineScope") }; l.run { iv.load(1) { error("run colog") } }; with(l) { launch { iv.load(1) { error("launch colog") } } } }
class Dsl { fun section(b: Dsl.() -> Unit) = Unit; fun <T> item(t: T, b: T.() -> Unit) = Unit; fun error(s: String) = Unit; val Int.dp get() = this }
fun dsl(b: Dsl.() -> Unit) = Dsl().apply(b)
fun useDsl(iv: ImageView) { dsl { section { item(1) { iv.load(1) { error("dsl") } } } }; dsl { iv.load(1) { section { error("dsl in") } } } }
fun loc(iv: ImageView) {
  class L { fun error(s: String) = Unit; fun g() { iv.load(1) { error("local class member") } }; inner class M { fun h() { iv.load(1) { error("local inner") } } } }
  val o = object { val error = { s: String -> Unit }; fun g() { iv.load(1) { error("anon prop") } } }
  val e = object { fun g() { iv.load(1) { error("before") } } }
  fun g() { iv.load(1) { error("before local fun") } }
  fun error(s: String) = Unit
  fun h() { iv.load(1) { error("after local fun") } }
  run { fun error(i: Int) = Unit; iv.load(1) { error("outer local fun"); error(1); error(2.0) } }
}
fun loc2(iv: ImageView) { iv.load(1) { error("not yet"); val error = { s: String -> Unit }; error("now") } }
fun loc3(iv: ImageView) { if (true) { val error = { s: String -> Unit } }; iv.load(1) { error("out of scope") } }
fun loc4(iv: ImageView) { for (error in listOf("a")) iv.load(1) { error(error) } }
fun loc5(iv: ImageView, error: String.(String) -> Unit) { iv.load(1) { error("one arg"); "a".error("b") } }
val Logger.lz by lazy { ImageView(null).load(1) { error("delegate of an extension property") } }
val Logger.gt get() = ImageView(null).load(1) { error("ext getter") }
var Logger.st: Int get() = 1; set(v) { ImageView(null).load(1) { error("ext setter") } }
class Cp(iv: ImageView, error: (String) -> Unit) { val x = iv.load(1) { error("ctor param in initializer") }; init { iv.load(1) { error("ctor param init") } }; val v = iv; fun f() = v.load(1) { error("ctor param not in scope") }; val g by lazy { iv.load(1) { error("ctor param in delegate") } }; val h get() = v.load(1) { error("getter no ctor param") } }
class Cs(iv: ImageView) { constructor(iv: ImageView, error: (String) -> Unit) : this(iv) { iv.load(1) { error("secondary ctor param") } } }
class Sup(iv: ImageView, error: (String) -> Unit) : Thread({ iv.load(1) { error("super arg ctor param") } })
class Sup2(iv: ImageView) : Hlp({ iv.load(1) { error("super arg own companion") } }) { companion object { fun error(s: String) = Unit } }
open class Hlp(f: () -> Unit) { fun error(s: String) = Unit }
class Sup3(iv: ImageView) : Hlp({ iv.load(1) { error("super arg inherited member") } })
class Sup4(iv: ImageView) : Hlp2({ iv.load(1) { error("super arg super's companion") } })
open class Hlp2(f: () -> Unit) { companion object { fun error(s: String) = Unit } }
enum class Ee(f: () -> Unit) { A({ ImageView(null).load(1) { error("enum arg companion") } }) { fun error(s: String) = Unit; fun q() = ImageView(null).load(1) { error("entry body") } }; companion object { fun error(s: String) = Unit } }
enum class Eg { A { override fun q() { ImageView(null).load(1) { error("entry body, enum member") } } }; open fun q() = Unit; fun error(s: String) = Unit }
annotation class An
data class Dt(val iv: ImageView, val error: (String) -> Unit = { iv.load(1) { error("own param default") } })
fun dflt(iv: ImageView, error: (String) -> Unit, x: Any = iv.load(1) { error("param default sees param") }) = Unit
fun dflt2(iv: ImageView, x: Any = iv.load(1) { error("param default sees later param") }, error: (String) -> Unit) = Unit
interface Itf { fun error(s: String); companion object { val c = ImageView(null).load(1) { error("interface companion") } } ; fun d(iv: ImageView) = iv.load(1) { error("interface default") }; class Ne { fun x(iv: ImageView) = iv.load(1) { error("nested in interface") } } }
object Ob : Logger() { val c = ImageView(null).load(1) { error("object inherits") }; class Ne { fun x(iv: ImageView) = iv.load(1) { error("nested in object inherits") } } }
class Oc { companion object : Logger(); fun x(iv: ImageView) = iv.load(1) { error("companion inherits") }; class Ne { fun x(iv: ImageView) = iv.load(1) { error("nested, companion inherits") }; class Nn { fun x(iv: ImageView) = iv.load(1) { error("nested nested, companion inherits") } } } }
class Od : Oe() { class Ne { fun x(iv: ImageView) = iv.load(1) { error("nested, outer's super companion") } } }
open class Oe { companion object { fun error(s: String) = Unit } }
class Of { inner class Lg : Logger() { fun x(iv: ImageView) = iv.load(1) { error("inner inherits") } }; fun x(iv: ImageView) = iv.load(1) { error("outer of inner") } }
class Og(l: LogOwner) : LogOwner by l { fun ImageView.x() = load(1) { error("delegated member extension") } }
