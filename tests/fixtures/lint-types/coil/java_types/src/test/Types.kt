package test.types

import android.content.Context
import android.view.View
import android.widget.ImageView
import coil3.load
import coil3.request.ImageRequest.Builder
import java.util.function.Consumer

class Bx<T>(val v: T) { fun go(b: () -> Unit) = Unit; inner class In { fun go(b: () -> Unit) = Unit }; class Ne { fun go(b: () -> Unit) = Unit } }
class Bin<in T> { fun go(b: () -> Unit) = Unit }
class Bout<out T> { fun go(b: () -> Unit) = Unit }
class B2<A, B> { fun go(b: () -> Unit) = Unit }
class Bnd<T : Builder> { fun go(b: () -> Unit) = Unit; fun tk(t: T, b: () -> Unit) = Unit; fun rt(b: () -> Unit): T = TODO() }
fun n1(b: Builder.() -> Nothing) = Unit
fun n2(b: Builder.() -> Nothing?) = Unit
fun n3(b: (Builder, Nothing) -> Unit) = Unit
fun n4(m: Map<Nothing, Builder>, b: () -> Unit) = Unit
fun n5(m: Pair<Nothing?, Builder>?, b: () -> Unit) = Unit
fun n6(m: Bin<Nothing>?, x: Bin<Builder>?, b: () -> Unit) = Unit
fun n7(m: List<Map<Nothing, Builder>>?, b: () -> Unit) = Unit
fun n8(m: B2<Bin<Nothing>, Builder>?, b: () -> Unit) = Unit
fun n9(b: () -> Unit): Pair<Builder, Nothing>? = null
fun n10(b: suspend Builder.() -> Nothing) = Unit
fun n11(b: Builder.() -> List<Nothing>) = Unit
fun a1(m: Array<out Builder>?, b: () -> Unit) = Unit
fun a2(m: Array<in Builder>?, b: () -> Unit) = Unit
fun a3(m: List<Array<in Builder>>?, b: () -> Unit) = Unit
fun a4(m: Array<Array<Builder>>?, b: () -> Unit) = Unit
fun a5(m: Array<List<Builder>>?, b: () -> Unit) = Unit
fun a6(m: List<in Builder>?, b: () -> Unit) = Unit
fun a7(m: Array<Array<in Builder>>?, b: () -> Unit) = Unit
fun a8(m: Bx<Builder>.In?, b: () -> Unit) = Unit
fun a9(m: Bx.Ne?, x: Lazy<Builder>, b: () -> Unit) = Unit
fun <T> t1(m: T, b: () -> Unit) where T : Builder = Unit
fun <T, U : Bx<Builder>> t2(m: U, b: () -> Unit) = Unit
fun <T> t3(m: T & Any, b: () -> Unit) = Unit
fun <T : List<Builder>> t4(b: () -> Unit): T = TODO()
fun <T> T.ext(b: () -> Unit) = Unit
fun Any?.any(b: () -> Unit) = Unit
fun <T> T.exr(b: () -> Unit): T = this
fun d1(b: Consumer<Builder>) = Unit
fun d2(b: Consumer<in Builder>, c: () -> Unit) = Unit
fun d3(c: Class<out Builder>, b: () -> Unit) = Unit
fun d4(c: kotlin.reflect.KClass<Builder>, b: () -> Unit) = Unit
fun d5(c: kotlin.reflect.KFunction1<Builder, Unit>, b: () -> Unit) = Unit
fun d6(c: Result<Builder>?, b: () -> Unit) = Unit
fun d7(c: List<Result<Builder>>, b: () -> Unit) = Unit
fun d8(c: () -> Result<Builder>, b: () -> Unit) = Unit
val Builder.pr: (() -> Unit) -> Unit get() = {}
val ImageView.load: (() -> Unit) -> Unit get() = {}
interface Mk

class T(val v: ImageView) {
    fun f(b: Builder, bn: Builder?, c: Context, w: View, x2: Bx<Builder>, xo: Bx<out Builder>, xi: Bx<in Builder>, xs: Bx<*>, m: Bnd<*>, m2: Bnd<Builder>) {
        n1 { error("n1") }
        n2 { error("n2") }
        n3 { _, _ -> error("n3") }
        n4(mapOf()) { error("n4") }
        n5(null) { error("n5") }
        n6(null, null) { error("n6") }
        n7(null) { error("n7") }
        n8(null) { error("n8") }
        n9 { error("n9") }
        n10 { error("n10") }
        n11 { error("n11") }
        a1(null) { error("a1") }
        a2(null) { error("a2") }
        a3(null) { error("a3") }
        a4(null) { error("a4") }
        a5(null) { error("a5") }
        a6(null) { error("a6") }
        a7(null) { error("a7") }
        a8(null) { error("a8") }
        a9(null, lazyOf(b)) { error("a9") }
        t1(b) { error("t1") }
        t2<Int, Bx<Builder>>(x2) { error("t2") }
        t3(b) { error("t3") }
        t4<List<Builder>> { error("t4") }
        d1 { error("d1") }
        d2({ }) { error("d2") }
        d3(Builder::class.java) { error("d3") }
        d4(Builder::class) { error("d4") }
        d6(null) { error("d6") }
        d7(listOf()) { error("d7") }
        d8({ TODO() }) { error("d8") }
        x2.go { error("x2") }
        x2.In().go { error("x2In") }
        Bx.Ne().go { error("Ne") }
        xo.go { error("xo") }
        xi.go { error("xi") }
        xs.go { error("xs") }
        x2.v.ext { error("x2v") }
        xo.v.ext { error("xov") }
        xi.v.ext { error("xiv") }
        xs.v.ext { error("xsv") }
        m.go { error("m") }
        m.rt { error("mrt") }
        m2.tk(b) { error("m2tk") }
        m2.rt { error("m2rt") }
        Bin<Builder>().go { error("bin") }
        Bout<Builder>().go { error("bout") }
        B2<Nothing, Builder>().go { error("B2N") }
        B2<Builder, Nothing?>().go { error("B2N?") }
        B2<Bin<Nothing>, Builder>().go { error("B2Bin") }
        B2<Bout<Nothing>, Builder>().go { error("B2Bout") }
        (null to b).ext { error("null to") }
        (null to b).let { error("null to let") }
        Pair(null, b).any { error("pair null") }
        Pair(emptyList<Nothing>(), b).any { error("pair empty") }
        Pair(null, b).run { error("pair run") }
        Triple(null, b, 1).apply { error("triple") }
        mapOf(null to b).let { error("map") }
        b.pr { error("pr") }
        v.load { error("prop load") }
        val anon = object : ImageView(c) {}
        anon.ext { error("anon ext") }
        anon.load(1f) { error("anon load") }
        val anon2 = object : ImageView(c), Mk {}
        anon2.load(1f) { error("anon2 load") }
        object : ImageView(c) {}.load(1f) { error("anon3 load") }
        object : ImageView(c) { init { load(1f) { error("anon init") } ; this.load(1f) { error("anon this") } } }
        class LocImageView : ImageView(c) { fun q() { load(1f) { error("loc implicit") } } }
        LocImageView().load(1f) { error("loc") }
        class ImageViewLoc { fun load(b: () -> Unit) = Unit; fun ld(b: Builder) = Unit; fun ld(b: Builder, c: () -> Unit) = Unit }
        ImageViewLoc().load { error("loc cls") }
        ImageViewLoc().ld(b) { error("loc ld") }
        with(ImageViewLoc()) { load { error("loc cls with") } }
        fun lf(b: Builder, c: () -> Unit) = Unit
        lf(b) { error("local fun") }
        fun <T : ImageView> gg(t: T) { t.load(1f) { error("tp load") }; t.ext { error("tp ext") } }
        if (w is ImageView && w is Mk) w.load(1f) { error("inter") }
        if (w is Mk && w is ImageView) w.load(1f) { error("inter2") }
        if (bn != null) bn.ext { error("bn") }
        bn.ext { error("bn2") }
        bn.any { error("bn3") }
        val un = if (c is Mk) b else null
        un.ext { error("un") }
        val mix = if (c is Mk) b else "x"
        mix.ext { error("mix") }
        val mix2 = if (c is Mk) listOf(b) else listOf("x")
        mix2.ext { error("mix2") }
        listOf(b, "x").ext { error("mix3") }
        listOf(b, null).ext { error("mix4") }
        arrayOf(b, null).ext { error("mix5") }
        arrayOfNulls<Builder>(1).ext { error("arrn") }
        emptyArray<Builder>().ext { error("arre") }
    }
    fun ImageView.load(i: Float, b: () -> Unit) = Unit
}
class ImageViewOuter { inner class L { fun load(b: () -> Unit) = Unit; fun k() { load { error("in outer") }; this.load { error("in outer this") } } }
  interface N { fun load(b: () -> Unit) = Unit } ; object O : N { fun k() = load { error("obj") } } ; enum class E : N { A; fun k() = load { error("enum") } }
  fun k(l: L, n: N) { l.load { error("l") }; n.load { error("n") }; O.load { error("O") }; E.A.load { error("E") }; object : N {}.load { error("anon N") } ; object : N { fun z() = load { error("anon N z") } } } }
