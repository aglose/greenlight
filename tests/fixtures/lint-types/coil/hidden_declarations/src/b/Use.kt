package b
import a.*
import android.content.Context
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest
fun String.load(a: Any?, b: () -> Unit) {}
val t1 = Svc(1)
val t2 = Svc("")
val t3 = Two(1)
val t4 = Real(1)
val t5 = Real("")
val t6 = MyImageView()
val t7 = FactImageView()
val t8 = pick(1)
val t9 = pick("")
val t10 = shadow()
fun f10() = shadow()
fun f11() = MyImageView()
fun f12() = FactImageView()
fun f13() = pick("")
fun f14() = pick(1)
class Host(c: Context) {
    val m1 = pick("")
    val m2 = pick(1)
    val m3 = shadow()
    val m4 = own()
    val m5 = MyImageView()
    val m6 = FactImageView()
    val m7 = ImageView(c)
    val m8 = ImageRequest.Builder(c)
    val m9 = localName()
    val m10 = inherited()
    val m11 = run { ImageView(c) }
    val m12 by lazy { ImageView(c) }
    fun own(): String = ""
    fun shadow(): String = ""
    fun e1() = shadow()
    fun use(v: ImageView) {
        m1.load(1) { error("m1") }; m2.load(1) { error("m2") }; m3.load(1) { error("m3") }; m4.load(1) { error("m4") }; m5.load(1) { error("m5") }; m6.load(1) { error("m6") }; m7.load(1) { error("m7") }; m8.apply { error("m8") }; m11.load(1) { error("m11") }; m12.load(1) { error("m12") }
        e1().load(1) { error("e1") }
        t1.load(1) { error("t1") }; t2.load(1) { error("t2") }; t3.load(1) { error("t3") }; t4.load(1) { error("t4") }; t5.load(1) { error("t5") }; t6.load(1) { error("t6") }; t7.load(1) { error("t7") }; t8.load(1) { error("t8") }; t9.load(1) { error("t9") }; t10.load(1) { error("t10") }
        f10().load(1) { error("f10") }; f11().load(1) { error("f11") }; f12().load(1) { error("f12") }; f13().load(1) { error("f13") }; f14().load(1) { error("f14") }
    }
}
fun localName(): ImageView = TODO()
open class Par { fun shadow(): String = ""; protected fun outerPick(a: Int): String = ""; private fun error2(): String = "" }
class Chi : Par() { val c1 = shadow(); val c2 = outerPick(1); val c3 = outerPick(""); val c4 = error2(); fun g() = shadow()
  companion object { val c5 = shadow(); fun k() = shadow(); fun error2(): String = "" }
  class Nst { val c6 = shadow(); val c7 = outerPick(1) }
  fun use() { c1.load(1) { error("c1") }; c2.load(1) { error("c2") }; c3.load(1) { error("c3") }; c4.load(1) { error("c4") }; g().load(1) { error("g") }; c5.load(1) { error("c5") }; k().load(1) { error("k") }; Nst().c6.load(1) { error("c6") }; Nst().c7.load(1) { error("c7") } } }
fun far(x: Chi, h: Host) { x.c1.load(1) { error("c1") }; x.c2.load(1) { error("c2") }; x.c3.load(1) { error("c3") }; x.c4.load(1) { error("c4") }; x.g().load(1) { error("g") }; Chi.c5.load(1) { error("c5") }; Chi.k().load(1) { error("k") }; Chi.Nst().c6.load(1) { error("c6") }; h.m1.load(1) { error("m1") }; h.m2.load(1) { error("m2") }; h.m3.load(1) { error("m3") }; h.m6.load(1) { error("m6") } }
