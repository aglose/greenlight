package test.locals

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// What a local declaration, a parameter or a loop hides, and where it does not yet.

fun use(vararg any: Any?): Any = any

@Composable @RemoteComposable
fun Scopes(p: Any, l: List<Any>) {
    do { val LocalDensity = 1 } while (LocalDensity == 1)
    do { val x = 1; val LocalDensity = 1; use(LocalDensity) } while (x == 1 && LocalDensity == use(LocalContext))
    for (LocalDensity in listOf(LocalDensity)) use(LocalDensity)
    when (val LocalDensity = LocalDensity) { else -> use(LocalDensity) }
    run { val (LocalDensity, b) = LocalDensity to 1; use(LocalDensity) }
    val f = { LocalDensity: Any -> LocalDensity }
    val f2 = { LocalDensity: Any, b: Any -> run { LocalDensity } }
    val f3: (LocalDensity: Int) -> Any = { LocalDensity }
    fun local(a: Any = LocalDensity, LocalDensity: Any = 1) = LocalDensity
    fun local2(LocalContext: Any, a: Any = LocalContext) = LocalContext
    run { val LocalDensity by lazy { LocalDensity }; use(LocalDensity) }
    run { lateinit var LocalDensity: Any; LocalDensity = 1; use(LocalDensity) }
    run { val LocalDensity: Any; LocalDensity = 1; use(LocalDensity) }
    run { fun LocalDensity() { }; use(LocalDensity) }
    run { fun LocalDensity() { }; LocalDensity(); use(LocalDensity()) ; use(::LocalDensity) }
    run { class LocalDensity; use(LocalDensity()) }
    run { val LocalDensity = { 1 }; LocalDensity(); use(LocalDensity) }
    try { val LocalDensity = 1 } catch (e: Exception) { use(LocalDensity) } finally { use(LocalDensity) }
    if (p == 1) { val LocalDensity = 1 } else { use(LocalDensity) }
    while (p == 1) { use(LocalDensity); val LocalDensity = 1; use(LocalDensity) }
    l.fold(1) { LocalDensity, b -> use(LocalDensity); 1 }
    l.fold(1) { _, LocalDensity -> use(LocalDensity); 1 }
    `LocalDensity`.current
    use(`LocalDensity`, "$`LocalDensity` ${`LocalDensity`}")
    val s = "é🙂🙂" + LocalDensity.current; use("👨‍👩‍👧", LocalDensity)
	use("	", LocalDensity)
    object { val LocalContext = 1; init { use(LocalContext, LocalDensity) }; val z = LocalContext }
    object { init { use(LocalContext, LocalDensity) }; val LocalContext = 1 }
    class K(a: Any = LocalDensity, val b: Any = LocalContext) { val LocalDensity = 1; val c = LocalDensity }
    class K2(LocalDensity: Any = LocalDensity) { val c = LocalDensity; fun d() { LocalDensity }; init { use(LocalDensity) } }
    class K3 { constructor(LocalDensity: Any) { use(LocalDensity, LocalContext) }; constructor() : this(LocalDensity) }
    var x: Any = 1
    x = LocalDensity.also { x = LocalContext }
    p.let { LocalDensity -> l.map { LocalDensity } }
    p.let { l.map { LocalDensity -> LocalDensity }; LocalDensity }
}

interface WithProp { val LocalDensity: Any; val String.LocalContext: Any get() = 1 }
@Composable @RemoteComposable
fun WithProp.Recv() { use(LocalDensity); use(LocalContext); with("") { use(LocalContext) }; "".apply { use(LocalContext, this@Recv.LocalDensity) }; "".LocalContext }
@Composable @RemoteComposable
fun Lit(w: WithProp) {
    object : WithProp by w { fun a() { LocalDensity }; fun b() { LocalContext } }
    object : WithProp { override val LocalDensity = 1; fun a() { LocalDensity } }
    val o = object { val LocalDensity = 1 }
    with(o) { use(LocalDensity) }
    o.apply { use(LocalDensity, LocalContext) }
    o.run { LocalDensity }
}
