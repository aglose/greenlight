package test.gen

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Drawable
import android.graphics.drawable.ColorDrawable
import android.os.Bundle
import android.os.Parcelable
import android.view.View
import android.widget.ImageView
import android.widget.TextView
import coil3.Image
import coil3.ColorImage
import coil3.asImage
import coil3.asDrawable
import coil3.load
import coil3.request.ImageRequest

fun <T> make(): T = TODO()
fun <T : Any> makeA(): T = TODO()
fun <T : View> makeV(): T = TODO()
fun <T : CharSequence> makeC(): T = TODO()
fun <T : String> makeS(): T = TODO()
fun <T : Drawable> makeD(): T = TODO()
fun <T : TextView?> makeN(): T = TODO()
fun <T : Image> makeI(): T = TODO()
fun <T : Comparable<T>> makeCo(): T = TODO()
fun <T : View> T.me(): T = this
fun <T : View> pair(a: T, b: T): T = a
fun <T : View> list(): List<T> = TODO()
fun <T : View> fn(): () -> T = TODO()
class H<T : View>(val t: T) { fun g(): T = t; fun <R : T> r(): R = TODO(); fun <R> any(): R = TODO() }
class Hk<T> { fun g(): T = TODO(); val p: T get() = TODO() }
inline fun <reified T : View> View.fnd(): T = TODO()
interface Img2 : Image
class Both2 : View(null), Marker
interface Marker
open class NonFin
class Fin
class U(val v: ImageView, val h: H<View>, val hs: H<*>, val hk: Hk<out View>, val hki: Hk<in View>, val hkImg: Hk<out Any?>) : Activity() {
    fun f(w: View, i: Intent, b: Bundle, a: Any, nf: NonFin, fin: Fin, m: Marker, d: Drawable, img: Image, t: Throwable) {
        v.load(1) { error(make()) }
        v.load(1) { error(makeA()) }
        v.load(1) { error(makeV()) }
        v.load(1) { error(makeC()) }
        v.load(1) { error(makeS()) }
        v.load(1) { error(makeD()) }
        v.load(1) { error(makeN()) }
        v.load(1) { error(makeI()) }
        v.load(1) { error(makeCo()) }
        v.load(1) { error(makeV<TextView>()) }
        v.load(1) { error(makeV<View>()) }
        v.load(1) { error(w.me()) }
        v.load(1) { error(makeV().me()) }
        v.load(1) { error(pair(w, v)) }
        v.load(1) { error(pair(w, makeV())) }
        v.load(1) { error(list().first()) }
        v.load(1) { error(list<View>().first()) }
        v.load(1) { error(fn()()) }
        v.load(1) { error(h.g()) }
        v.load(1) { error(h.t) }
        v.load(1) { error(h.r()) }
        v.load(1) { error(h.any()) }
        v.load(1) { error(hs.g()) }
        v.load(1) { error(hk.g()) }
        v.load(1) { error(hk.p) }
        v.load(1) { error(hki.g()!!) }
        v.load(1) { error(hki.p!!) }
        v.load(1) { error(hkImg.p!!) }
        v.load(1) { error(w.fnd()) }
        v.load(1) { error(w.fnd<TextView>()) }
        v.load(1) { error(findViewById(1)) }
        v.load(1) { error(w.findViewById(1)) }
        v.load(1) { error(findViewById<View>(1)) }
        v.load(1) { error(findViewById<View>(1)!!) }
        v.load(1) { error(requireViewById(1)) }
        v.load(1) { error(w.findViewWithTag("x")) }
        v.load(1) { error(findViewById(1) ?: w) }
        v.load(1) { error(i.getParcelableExtra("x")) }
        v.load(1) { error(i.getParcelableExtra("x")!!) }
        v.load(1) { error(i.getParcelableExtra<Parcelable>("x")!!) }
        v.load(1) { error(b.getParcelable("x")!!) }
        v.load(1) { error(b.getSerializable("x")!!) }
        v.load(1) { error(b.get("x")!!) }
        v.load(1) { error(getSystemService(Context.WINDOW_SERVICE)) }
        v.load(1) { error(getSystemService(android.view.WindowManager::class.java)) }
        v.load(1) { error(w.tag) }
        v.load(1) { error(w.tag!!) }
        v.load(1) { error(a) }
        v.load(1) { error(nf) }
        v.load(1) { error(fin) }
        v.load(1) { error(m) }
        v.load(1) { error(d) }
        v.load(1) { error(d.asImage()) }
        v.load(1) { error(img.asDrawable(resources)) }
        v.load(1) { error(ColorDrawable(1).asImage()) }
        v.load(1) { error(ColorImage(1)) }
        v.load(1) { error(img.toString()) }
        v.load(1) { error(img.width) }
        v.load(1) { error(if (a is Image) a else d) }
        v.load(1) { error(if (a is Image) a else "x") }
        v.load(1) { error(when (a) { is Image -> a; is Drawable -> a.asImage(); else -> null }) }
        v.load(1) { error(when (a) { is String -> a; else -> "none" }) }
        v.load(1) { error(a as? String ?: "none") }
        v.load(1) { error(a as? Image ?: "none") }
        v.load(1) { error(run { make() }) }
        v.load(1) { error(run<Any> { img }) }
        v.load(1) { error(listOf(img).first()) }
        v.load(1) { error(listOf(img, "x").first()) }
        v.load(1) { error(listOf(img)) }
        v.load(1) { error(listOf("x", 1).first()) }
        v.load(1) { error(mapOf("a" to img)["a"]) }
        v.load(1) { error(mapOf("a" to "b")["a"]!!) }
        v.load(1) { error(runCatching { img }.getOrNull()) }
        v.load(1) { error(runCatching { "x" }.getOrThrow()) }
        v.load(1) { error(runCatching { "x" }.getOrDefault("y")) }
        v.load(1) { error(runCatching { "x" }.getOrElse { "z" }) }
        v.load(1) { error(runCatching { "x" }.getOrDefault(img)) }
        v.load(1) { error(lazy { img }.value) }
        v.load(1) { error(lazy { "x" }.value) }
        v.load(1) { error(img.let { it }) }
        v.load(1) { error(img.let { "x" }) }
        v.load(1) { error("x".let { img }) }
        v.load(1) { error(img.takeIf { true }) }
        v.load(1) { error(requireNotNull(a as? Image)) }
        v.load(1) { error(checkNotNull(t.message)) }
        v.load(1) { error(t.message ?: img) }
        v.load(1) { error(t.localizedMessage) }
        v.load(1) { error(t.localizedMessage!!) }
        v.load(1) { error(t.cause ?: t) }
        v.load(1) { error(t.stackTrace) }
        v.load(1) { error(t.stackTraceToString()) }
        v.load(1) { error(t.javaClass) }
        v.load(1) { error(t::class) }
        v.load(1) { error(t::class.simpleName!!) }
        v.load(1) { error(this) }
        v.load(1) { error(this@U) }
        v.load(1) { error(this@load) }
        v.load(1) { error(super.toString()) }
        v.load(1) { error(resources.getDrawable(1)) }
        v.load(1) { error(android.graphics.BitmapFactory.decodeFile("x")) }
        v.load(1) { error(android.graphics.BitmapFactory.decodeFile("x").asImage()) }
        v.load(1) { error(object : Image by img {}) }
        v.load(1) { error(object : Marker {}) }
        v.load(1) { error(NonFin()) }
        v.load(1) { error(Both2()) }
    }
}
