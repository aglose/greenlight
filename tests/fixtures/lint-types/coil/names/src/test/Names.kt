package test.names

import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.request.ImageRequest.Builder
import lib.Size
import lib.Url
import lib.load as loadPic
import lib.show as load
import lib.conf as plain
import lib.plain as conf
import coil3.load as coilLoad

class ImageViewA {
    fun load(f: () -> Unit) = Unit
    internal fun load(i: Int, f: () -> Unit) = Unit
    @JvmName("other") fun load(i: Long, f: () -> Unit) = Unit
    fun load(s: Size, f: () -> Unit) = Unit
    internal fun load(s: Url, f: () -> Unit) = Unit
    private fun load(s: String, f: () -> Unit) = Unit
    @JvmSynthetic fun load(s: Char, f: () -> Unit) = Unit
    @JvmName("load") fun fetch(f: () -> Unit) = Unit
    suspend fun load(s: Float, f: () -> Unit) = Unit
    inline fun load(s: Double, crossinline f: () -> Unit) = Unit
    inline fun <reified T> load(s: T, x: Int, f: () -> Unit) = Unit
    fun load(s: Size): (() -> Unit) -> Unit = {}
    fun p() { load("a") { error("private") }; load(1) { error("internal, implicit") } }
    fun <T : ImageView> T.load(f: (T) -> Unit) = Unit
    companion object { fun load(f: () -> Unit) = Unit; @JvmStatic fun load(i: Int, f: () -> Unit) = Unit }
    object Inner { fun load(f: () -> Unit) = Unit }
}
@JvmName("showIt") fun ImageView.load(i: Int, f: () -> Unit) = Unit
@JvmName("load") fun ImageView.display(f: () -> Unit) = Unit
fun ImageView.load(s: Size, f: () -> Unit) = Unit
fun ImageView.show(s: Size, f: Builder.() -> Unit) = Unit
fun sz(s: Size, f: () -> Unit): Builder = TODO()
fun szr(f: () -> Unit): Size = TODO()
internal fun ImageView.load(l: Long, f: () -> Unit) = Unit
inline fun <reified T> ImageView.load(f: () -> T, x: T) = Unit
class ImageViewUrl(val u: Url)
val ImageView.load get() = 1
typealias Vs<T> = Map<T, ImageView>
fun <K, V> Map<K, V>.load(f: () -> Unit) = Unit
fun Any.load(c: Context, f: () -> Unit) = Unit
val loader: ImageViewA = ImageViewA()

suspend fun names(iv: ImageView, a: ImageViewA, vs: Vs<Int>, c: Context) {
    iv.loadPic { error("1 alias of load") }
    iv.load { error("2 alias load of show") }
    plain { error("3 alias of conf") }
    conf { error("4 alias of plain") }
    iv.coilLoad(1) { error("5 alias of coil") }
    a.load { error("6") }
    a.load(1) { error("7 internal") }
    a.load(1L) { error("8 JvmName") }
    a.load(Size(1)) { error("9 value class param") }
    a.load(Url("")) { error("10 internal value class param") }
    a.load('c') { error("11 synthetic") }
    a.fetch { error("12 JvmName load") }
    a.load(1f) { error("13 suspend") }
    a.load(1.0) { error("14 inline") }
    a.load<String>("", 1) { error("15 reified") }
    a.load(Size(1))({ error("16 returned") })
    ImageViewA.load { error("17 companion") }
    ImageViewA.load(1) { error("18 static companion") }
    ImageViewA.Inner.load { error("19 object") }
    iv.load(1) { error("20 JvmName ext") }
    iv.display { error("21 JvmName load ext") }
    iv.load(Size(1)) { error("22 ext value class") }
    iv.show(Size(1)) { error("23 ext value class builder") }
    sz(Size(1)) { error("24") }
    szr { error("25") }
    iv.load(1L) { error("26 internal ext") }
    iv.load({ error("27 reified ext") }, 1)
    vs.load { error("28 alias with arg") }
    ImageViewUrl(Url("")).u.load { error("29") }
    ImageViewUrl(Url("")).load(c) { error("30") }
    with(a) { load { error("31") }; load(1) { error("32") }; load(Size(1)) { error("33") }; load(1L) { error("34") }; iv.load { v: ImageView -> error("35") } }
    loader.load { error("36") }
    loader?.load(1) { error("37") }
    class ImageViewLocal { fun load(f: () -> Unit) = Unit }
    ImageViewLocal().load { error("38 local class") }
    val o = object : ImageView(c) { fun load(f: () -> Unit) = Unit }
    o.load { error("39 anonymous") }
    o.load(1) { error("40 anonymous ext") }
    class LocV : ImageView(c)
    LocV().load(1) { error("41 local subclass ext") }
    fun ImageViewLocal.load(i: Int, f: () -> Unit) = Unit
    ImageViewLocal().load(1) { error("42 local class local ext") }
    val av: ImageView? = null
    av?.load(1) { error("43") }
    av.load(c) { error("44 nullable") }
    (iv to 1).load(c) { error("45 pair") }
    (iv to 1).first.load(c) { error("46 first") }
    { x: ImageView -> 1 }.load(c) { error("47 fn") }
    ImageViewA::class.load(c) { error("48 class") }
    ImageViewA::p.load(c) { error("49 ref") }
    this_(iv).load(c) { error("50") }
    arrayOf(arrayOf(iv)).load(c) { error("51") }
    (null as ImageView?).load(c) { error("52") }
    (c as Any as ImageView).load(c) { error("53") }
    emptyList<ImageView>().load(c) { error("54") }
    emptyList<Nothing>().load(c) { error("55") }
}
fun <T> this_(t: T): T = t
abstract class ImageViewG<T> { abstract fun load(t: T, f: () -> Unit); open internal fun load(f: () -> Unit) = Unit }
class GImpl : ImageViewG<Size>() { override fun load(t: Size, f: () -> Unit) = Unit; fun q() { load(Size(1)) { error("56 override") }; load { error("57") } } }
fun gg(g: ImageViewG<Size>, h: ImageViewG<Int>) { g.load(Size(1)) { error("58") }; h.load(1) { error("59") }; h.load { error("60") }; GImpl().load(Size(2)) { error("61") }; (GImpl() as ImageViewG<*>).load { error("62") } }
