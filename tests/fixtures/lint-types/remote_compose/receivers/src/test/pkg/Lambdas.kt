package test.lambdas

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// A lambda has a receiver where its place says so, however far the function type is written from it.

fun use(vararg any: Any?): Any = any
val Rec.LocalDensity: Any get() = 1
val <T : Number> T.LocalContext: Any get() = 1
class Rec
fun rec(f: Rec.() -> Unit) {}
fun rec2(a: Any, f: Rec.(Any) -> Unit = {}) {}
fun <T> gen(a: T, f: T.() -> Unit) {}
val recf: Rec.() -> Unit = {}
typealias RecF = Rec.() -> Unit
fun rec3(f: RecF) {}
fun rec4(f: (Rec.() -> Unit)?) {}
fun interface Fi { fun Rec.go() }
fun rec5(f: Fi) {}
@DslMarker annotation class Dm

@Composable @RemoteComposable
fun Ext(r: Rec, i: Int, rn: Rec?) {
    rec { use(LocalDensity) }
    rec2(1) { use(LocalDensity) }
    rec2(f = { use(LocalDensity) }, a = LocalDensity)
    gen(r) { use(LocalDensity) }
    gen(i) { use(LocalDensity, LocalContext) }
    gen(rn) { use(LocalDensity) }
    rec3 { use(LocalDensity) }
    rec4 { use(LocalDensity) }
    rec5 { use(LocalDensity) }
    rec(fun Rec.() { use(LocalDensity) })
    rec(fun(r: Rec) { use(LocalDensity) })
    val f: Rec.() -> Unit = { use(LocalDensity) }
    val f2: RecF = { use(LocalDensity) }
    val f3 = fun Rec.() { use(LocalDensity) }
    val f4: Rec.() -> Unit = if (i == 1) { { use(LocalDensity) } } else { { use(LocalDensity) } }
    var f5: Rec.() -> Unit = {}
    f5 = { use(LocalDensity) }
    val f6 = { use(LocalDensity) } as Rec.() -> Unit
    fun Rec.loc() { use(LocalDensity) }
    listOf<Rec.() -> Unit>({ use(LocalDensity) })
    listOf(1).map<Int, Rec.() -> Unit> { { use(LocalDensity) } }
    val m: Map<String, Rec.() -> Unit> = mapOf("a" to { use(LocalDensity) })
    val m2: Map<String, Rec.() -> Unit> = mapOf(Pair("a", { use(LocalDensity) }))
    buildList<Any> { use(LocalDensity); this.add(LocalContext) }
    buildString { use(LocalDensity) }
    sequence<Any> { yield(LocalDensity) }
    listOf(r).forEach { it.apply { use(LocalDensity) } }
    listOf(r).first().run { use(LocalDensity) }
    r.also { use(LocalDensity) }.apply { use(LocalDensity) }
    rn?.apply { use(LocalDensity) }
    (rn ?: r).apply { use(LocalDensity) }
    ext1()
}
fun ext1(): Rec.() -> Unit = { println(LocalDensity) }
@Composable @RemoteComposable
fun Ret(): Rec.() -> Unit = { use(LocalDensity) }
@Composable @RemoteComposable
fun Ret2(): Rec.() -> Unit { return { use(LocalDensity) } }
@Composable @RemoteComposable
fun Def(f: Rec.() -> Unit = { use(LocalDensity) }, g: (Rec) -> Unit = { use(LocalDensity) }) {}
@Composable @RemoteComposable
fun Rec.Fun() { use(LocalDensity) }
val Rec.prop: Any @Composable @RemoteComposable get() = LocalDensity
class InR { @Composable @RemoteComposable fun Rec.a() = LocalDensity; val Int.b: Any @Composable @RemoteComposable get() = LocalContext }
class Box<T>(val v: T) { fun on(f: T.() -> Unit) {}; inner class In { fun on(f: T.() -> Unit) {} } }
@Composable @RemoteComposable
fun Boxes(b: Box<Rec>, c: Box<out Rec>, d: Box<*>) { b.on { LocalDensity }; b.In().on { LocalDensity }; c.on { LocalDensity }; d.on { LocalDensity }; with(b) { on { LocalDensity } }; Box(Rec()).on { LocalDensity } }
