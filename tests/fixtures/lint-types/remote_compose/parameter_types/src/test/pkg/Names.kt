package test.names

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity

// The annotations and `RemoteModifier` are those that resolve: a class around or above a function, a
// type parameter or a local class can have the name.

fun use(vararg any: Any?): Any = any
open class AnnBase { annotation class RemoteComposable; annotation class Composable; interface RemoteModifier }
class AnnSub : AnnBase() {
    @Composable @RemoteComposable fun A(m: RemoteModifier) { use(LocalDensity) }
    @androidx.compose.runtime.Composable @androidx.compose.remote.creation.compose.layout.RemoteComposable fun B(m: RemoteModifier) { use(LocalDensity) }
    @androidx.compose.runtime.Composable @androidx.compose.remote.creation.compose.layout.RemoteComposable fun B2(m: androidx.compose.remote.creation.compose.modifier.RemoteModifier) { use(LocalDensity) }
}
class AnnOwn {
    annotation class RemoteComposable
    @Composable @RemoteComposable fun A(m: RemoteModifier) { use(LocalDensity) }
    companion object { @Composable @RemoteComposable fun A(m: RemoteModifier) { use(LocalDensity) } }
    class In { @Composable @RemoteComposable fun A(m: RemoteModifier) { use(LocalDensity) } }
}
class AnnComp {
    companion object { annotation class RemoteComposable; interface RemoteModifier }
    @Composable @RemoteComposable fun A(m: RemoteModifier) { use(LocalDensity) }
}
open class AnnComp2 { companion object { annotation class RemoteComposable; interface RemoteModifier } }
class AnnComp3 : AnnComp2() {
    @Composable @RemoteComposable fun A(m: RemoteModifier) { use(LocalDensity) }
}
interface AnnI { annotation class RemoteComposable; interface RemoteModifier }
class AnnImpl : AnnI {
    @Composable @RemoteComposable fun A(m: RemoteModifier) { use(LocalDensity) }
}
@Composable @RemoteComposable
fun <RemoteModifier> Tp(m: RemoteModifier) { use(LocalDensity) }
class TpC<RemoteModifier> { @Composable @RemoteComposable fun Tp(m: RemoteModifier) {}
  inner class I { @Composable @RemoteComposable fun Tp(m: RemoteModifier) {} }
  class N { @Composable @RemoteComposable fun Tp(m: RemoteModifier) {} } }
fun loc() {
    open class RemoteModifier
    class L { @Composable @RemoteComposable fun F(m: RemoteModifier) {} }
    object { @Composable @RemoteComposable fun F(m: RemoteModifier) {} }
}
fun loc2() {
    open class Local1 : RemoteModifier.Element
    class L { @Composable @RemoteComposable fun F(m: Local1) {} ; @Composable @RemoteComposable fun G(l: Local1, m: RemoteModifier) {} }
}
@RemoteComposable @Composable @RemoteComposable @Composable
fun Twice(m: RemoteModifier) { use(LocalDensity) }
@receiver:Composable @RemoteComposable fun String.Rec(m: RemoteModifier) { use(LocalDensity) }
@Composable() @RemoteComposable() fun Paren(m: RemoteModifier) { use(LocalDensity) }
@Composable
// comment
/* c */ @RemoteComposable /** kdoc? */
fun
/* x */ Fmt
(
    m
    :
    RemoteModifier
)
{ use(LocalDensity) }
@Composable @RemoteComposable fun `Back ticks`(`modifier`: RemoteModifier, `m`: RemoteModifier) {}
@Composable @RemoteComposable fun Back2(`m`: RemoteModifier) {}
@Composable @RemoteComposable fun Emoji(a: String = "🙂é", m: RemoteModifier = RemoteModifier, /* 🙂 */ b: Int) {}
@Composable @RemoteComposable fun Emoji2(/* 🙂é漢 */ m: RemoteModifier = RemoteModifier) {}
