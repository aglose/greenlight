package test.casts

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity

// An implicit receiver that is cast has the members of what it is cast to: by `is`, `as`, `===`, a
// contract, or a check of another name for it.

fun use(vararg any: Any?): Any = any
class Has { val LocalDensity = 1; val LocalContext get() = 2 }
interface Marker
class Has2 : Marker { val LocalDensity = 1 }

@Composable @RemoteComposable
fun Any.Smart() {
    if (this is Has) { use(LocalDensity); use(LocalContext) } else use(LocalDensity)
    use(LocalDensity)
}

@Composable @RemoteComposable
fun Any.SmartReturn() {
    if (this !is Has) return
    use(LocalDensity)
}

@Composable @RemoteComposable
fun Any.SmartWhen() {
    when (this) {
        is Has -> use(LocalDensity)
        else -> use(LocalDensity)
    }
}

@Composable @RemoteComposable
fun Any.SmartCast() {
    this as Has
    use(LocalDensity)
}

@Composable @RemoteComposable
fun Any.SmartRequire() {
    require(this is Has)
    use(LocalDensity)
}

@Composable @RemoteComposable
fun Any.SmartAnd() {
    this is Has && LocalDensity == 1
    if (this !is Has || LocalDensity == 1) return
}

@Composable @RemoteComposable
fun Any.SmartWith(a: Any) {
    with(a) { if (this is Has) use(LocalDensity) else use(LocalDensity) }
    with(a) { if (this@SmartWith is Has) use(LocalDensity) else use(LocalDensity) }
}

@Composable @RemoteComposable
fun Smart(a: Any) {
    if (a is Has) with(a) { use(LocalDensity) }
    if (a is Has) a.apply { use(LocalDensity) }
    (a as? Has)?.apply { use(LocalDensity) }
    (a as? Has)?.run { use(LocalDensity) }
    a.run { use(LocalDensity) }
    if (a !is Has) return
    with(a) { use(LocalDensity) }
}

@Composable @RemoteComposable
fun Alias(a: Any) {
    val b = a
    if (b is Has) with(a) { use(LocalDensity) }
    val isHas = a is Has
    if (isHas) with(a) { use(LocalDensity) }
}

@Composable @RemoteComposable
fun <T> Generic(a: T, b: T & Any) where T : Marker {
    with(a) { use(LocalDensity) }
    if (a is Has2) with(a) { use(LocalDensity) }
    b.apply { if (this is Has2) use(LocalDensity) }
}

@Composable @RemoteComposable
fun <T : Has> T.Bound() { use(LocalDensity) }

@Composable @RemoteComposable
fun <T> T.Where() where T : Any, T : Has { use(LocalDensity) }

@Composable @RemoteComposable
fun <T : Has, U : T> U.Bound2() { use(LocalDensity) }

@Composable @RemoteComposable
fun <T : Has> Bound3(t: T, l: List<T>) { with(t) { use(LocalDensity) }; t.apply { use(LocalDensity) }; l.first().apply { use(LocalDensity) }; l.forEach { it.run { use(LocalDensity) } } }

abstract class Sm : Marker {
    @Composable @RemoteComposable
    fun InClass() {
        if (this is Has3) use(LocalDensity) else use(LocalDensity)
        when (this) { is Has3 -> use(LocalDensity); else -> use(LocalDensity) }
    }
}
class Has3 : Sm() { val LocalDensity = 1 }

class Gen<T : Has> {
    @Composable @RemoteComposable
    fun T.Bound() { use(LocalDensity) }
    @Composable @RemoteComposable
    fun Lam(f: T.() -> Unit, t: T) { t.f(); val g: T.() -> Unit = { use(LocalDensity) } ; val h = fun T.() { use(LocalDensity) } }
}

@Composable @RemoteComposable
fun Any.Eq(h: Has) {
    if (this == h) use(LocalDensity)
    if (this === h) use(LocalDensity)
    if (h == this) use(LocalDensity)
    val self = this
    if (self is Has) use(LocalDensity)
    if (self is Has) self.run { use(LocalDensity) }
    if (isHas()) use(LocalDensity)
    if (this.isHas()) use(LocalDensity)
    val b = this is Has
    if (b) use(LocalDensity)
    when { this is Has -> use(LocalDensity) }
    when (val s = this) { is Has -> use(LocalDensity) }
    (this as? Has)?.let { use(LocalDensity) }
    (this as? Has) ?: return
    use(LocalDensity)
}
@OptIn(kotlin.contracts.ExperimentalContracts::class)
fun Any.isHas(): Boolean { kotlin.contracts.contract { returns(true) implies (this@isHas is Has) }; return this is Has }

@Composable @RemoteComposable
fun Any.Con(a: Any) {
    checkIt(a)
    with(a) { use(LocalDensity) }
    if (isHas()) use(LocalDensity)
    checkIt(this)
    use(LocalDensity)
}
@OptIn(kotlin.contracts.ExperimentalContracts::class)
fun checkIt(a: Any) { kotlin.contracts.contract { returns() implies (a is Has) } }
