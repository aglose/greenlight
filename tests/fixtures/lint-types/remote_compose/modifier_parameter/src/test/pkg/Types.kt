package test.pkg

import androidx.compose.remote.creation.compose.layout.RemoteComposable
import androidx.compose.remote.creation.compose.modifier.HeightInModifier
import androidx.compose.remote.creation.compose.modifier.RemoteModifier
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp

interface OwnModifier : RemoteModifier

abstract class DeepModifier : OwnModifier

typealias ModifierAlias = RemoteModifier

typealias ElementAlias = RemoteModifier.Element

@Composable
@RemoteComposable
fun Nullable(modifier: RemoteModifier? = null) {
}

@Composable
@RemoteComposable
fun NullableWrong(m: RemoteModifier?) {
}

@Composable
@RemoteComposable
fun Own(modifier: OwnModifier) {
}

@Composable
@RemoteComposable
fun Deep(modifier: DeepModifier, second: RemoteModifier) {
}

@Composable
@RemoteComposable
fun Alias(modifier: ModifierAlias = RemoteModifier) {
}

@Composable
@RemoteComposable
fun AliasWrong(m: ModifierAlias = RemoteModifier) {
}

@Composable
@RemoteComposable
fun AliasElement(modifier: ElementAlias) {
}

@Composable
@RemoteComposable
fun CompanionType(modifier: RemoteModifier.Companion) {
}

@Composable
@RemoteComposable
fun Library(modifier: HeightInModifier) {
}

@Composable
@RemoteComposable
fun <T : RemoteModifier> Generic(modifier: T) {
}

@Composable
@RemoteComposable
fun <T> GenericWhere(m: T) where T : Any, T : RemoteModifier.Element {
}

@Composable
@RemoteComposable
fun <T> Unbounded(m: T) {
}

@Composable
@RemoteComposable
fun Vararg(vararg modifiers: RemoteModifier) {
}

@Composable
@RemoteComposable
fun Lists(modifiers: List<RemoteModifier>, block: () -> RemoteModifier, other: RemoteModifier.() -> Unit, array: Array<RemoteModifier>) {
}

@Composable
@RemoteComposable
fun Phone(m: Modifier = Modifier) {
}

@Composable
@RemoteComposable
fun PhoneFirst(phone: Modifier = Modifier, m: RemoteModifier) {
}

@Composable
@RemoteComposable
fun RemoteModifier.Receiver(m: Int = 1) {
}

@Composable
@RemoteComposable
fun RemoteModifier.ReceiverAndParameter(first: Int = 1, m: RemoteModifier = RemoteModifier) {
}

@Composable
@RemoteComposable
fun RemoteModifier.ReceiverFirst(modifier: RemoteModifier = RemoteModifier) {
}

@Composable
@RemoteComposable
fun ValueClass(size: Dp, m: RemoteModifier) {
}

@Composable
@RemoteComposable
fun Dp.ValueClassReceiver(m: RemoteModifier) {
}

class Holder<M : RemoteModifier> {
    @Composable
    @RemoteComposable
    fun ClassParameter(m: M) {
    }

    interface RemoteModifier

    @Composable
    @RemoteComposable
    fun Shadowed(m: RemoteModifier) {
    }
}
